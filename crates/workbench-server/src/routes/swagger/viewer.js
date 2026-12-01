"use strict";

const statusLine = document.getElementById("status");
const tokenInput = document.getElementById("token");
const fileInput = document.getElementById("file");

function showContract(spec) {
  if (!spec.openapi || !spec.paths) throw new Error("OpenAPI 명세 형식을 확인하세요.");
  SwaggerUIBundle({
    dom_id: "#swagger-ui",
    spec,
    validatorUrl: null,
    supportedSubmitMethods: [],
    defaultModelsExpandDepth: 0,
    docExpansion: "list",
    deepLinking: true,
  });
  statusLine.textContent = "";
}

document.getElementById("connect").addEventListener("submit", async (event) => {
  event.preventDefault();
  const token = tokenInput.value.trim();
  tokenInput.value = "";
  try {
    const response = await fetch("/openapi.json", {
      headers: { Authorization: "Bearer " + token },
      credentials: "omit",
      cache: "no-store",
      redirect: "error",
    });
    if (!response.ok) throw new Error(`명세 조회 실패 (HTTP ${response.status}). 토큰을 확인하세요.`);
    showContract(await response.json());
  } catch (error) {
    statusLine.textContent = error.message;
  }
});

fileInput.addEventListener("change", async () => {
  const [file] = fileInput.files;
  if (!file) return;
  try {
    showContract(JSON.parse(await file.text()));
  } catch {
    statusLine.textContent = "선택한 파일에서 OpenAPI JSON 명세를 읽을 수 없습니다.";
  }
});
