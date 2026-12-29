//! 소유자 자격 증명을 소유자 주체로 해석하는 서버 쪽 부분. 신원 자체는 `workbench-lifecycle`에 있다.

use sha2::{Digest, Sha256};
pub use workbench_lifecycle::identity::*;
use workbench_protocol::AuthenticatedPrincipal;
use workbench_server::auth::CredentialResolver;

/// 소유자 자격 증명 → 소유자 주체. 소유자 클라이언트(데스크톱 Rust·CLI)는 브라우저가 아니므로 Origin이 있으면 받지
/// 않는다(WebView가 자격 증명을 얻어도 쓰지 못하게).
pub struct OwnerResolver {
    digest: [u8; 32],
}

impl OwnerResolver {
    pub fn new(identity: &OwnerIdentity) -> Self {
        Self {
            digest: identity.token_digest(),
        }
    }
}

impl CredentialResolver for OwnerResolver {
    fn resolve(&self, bearer: &str, origin: Option<&str>) -> Option<AuthenticatedPrincipal> {
        if origin.is_some() {
            return None;
        }
        let presented: [u8; 32] = Sha256::digest(bearer.as_bytes()).into();
        let mut diff = 0u8;
        for (a, b) in presented.iter().zip(self.digest.iter()) {
            diff |= a ^ b;
        }
        (diff == 0).then(AuthenticatedPrincipal::owner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_owner_token_without_an_origin_resolves_to_the_owner() {
        let generated = OwnerIdentity::generate();
        let resolver = OwnerResolver::new(generated.identity());
        assert_eq!(
            resolver.resolve(generated.token(), None),
            Some(AuthenticatedPrincipal::owner())
        );
        assert_eq!(
            resolver.resolve(generated.token(), Some("tauri://localhost")),
            None
        );
        assert_eq!(resolver.resolve("forged", None), None);
    }
}
