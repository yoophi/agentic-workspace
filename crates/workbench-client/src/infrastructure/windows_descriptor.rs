//! Inspect the open handle, so a path replacement cannot redirect the credential read.
use crate::ports::ClientError;
use std::{
    fs::File,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree},
    Security::{
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        EqualSid, GetAce, GetTokenInformation, IsWellKnownSid, TokenUser,
        WinCreatorOwnerRightsSid, WinLocalSystemSid, ACCESS_ALLOWED_ACE,
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_OPEN_REPARSE_POINT,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

pub(super) fn open_private_file_for_descriptor(path: &Path) -> Result<File, ClientError> {
    if !path.is_absolute() || path.as_os_str().encode_wide().any(|c| c == 0) {
        return Err(ClientError::PrivateState);
    }
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => ClientError::Unavailable,
            _ => ClientError::PrivateState,
        })?;
    if !private_file(&file) {
        return Err(ClientError::PrivateState);
    }
    Ok(file)
}

fn private_file(file: &File) -> bool {
    let handle = file.as_raw_handle();
    // SAFETY: the handle is borrowed for the duration of the checks. All variable-length
    // token data stays in the aligned storage until the final SID comparison.
    unsafe {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if GetFileInformationByHandle(handle, &mut info) == 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || info.nNumberOfLinks != 1
        {
            return false;
        }
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut buffer = [0usize; 128];
        let mut len = 0;
        let ok = GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(),
            std::mem::size_of_val(&buffer) as u32, &mut len);
        CloseHandle(token);
        if ok == 0 {
            return false;
        }
        let user = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let (mut owner, mut acl, mut descriptor) = (null_mut(), null_mut(), null_mut());
        if GetSecurityInfo(handle, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner, null_mut(), &mut acl, null_mut(), &mut descriptor) != 0 {
            return false;
        }
        // The owner and ACL point inside descriptor. Accept only the server's private DACL.
        let valid = !owner.is_null() && !acl.is_null() && EqualSid(user, owner) != 0
            && (0..u32::from((*acl).AceCount)).all(|index| {
                let mut ptr = null_mut();
                if GetAce(acl, index, &mut ptr) == 0 {
                    return false;
                }
                let ace = ptr.cast::<ACCESS_ALLOWED_ACE>();
                if (*ace).Header.AceType != 0 {
                    return false;
                }
                let sid = std::ptr::addr_of_mut!((*ace).SidStart).cast();
                EqualSid(sid, user) != 0 || IsWellKnownSid(sid, WinCreatorOwnerRightsSid) != 0
                    || IsWellKnownSid(sid, WinLocalSystemSid) != 0
            });
        LocalFree(descriptor);
        valid
    }
}
