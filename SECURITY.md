# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |
| < 0.1 | No |

Siphon is pre-1.0: only the latest minor release receives security fixes.

## Reporting a vulnerability

Do not open a public issue, discussion or pull request for a security problem.

Preferred channels:

- GitHub Private Vulnerability Reporting: [INSERT GITHUB SECURITY ADVISORY URL]
- Email: [INSERT SECURITY EMAIL]

Include, when possible:

- Affected Siphon version and operating system
- A description of the issue and its impact
- Reproduction steps or a minimal proof of concept
- Relevant logs, with tokens and personal data removed

Never include real credentials, signed URLs or personal data in a report.

## Response expectations

- Acknowledgement within 3 business days.
- Initial assessment within 7 business days.
- Fix and coordinated disclosure targeted at 30 days for high severity and 90 days otherwise, depending on complexity.

We will credit the reporter in the advisory unless anonymity is requested.

## Scope

Siphon is a desktop download manager, so these classes matter most:

- **Path traversal and filename abuse** from `Content-Disposition`, URL paths or redirects; downloads must stay inside the chosen directory.
- **HTTP header trust**: `Content-Length` / `Content-Range` mismatches, redirect handling, `ETag` / `If-Range` validation.
- **URL validation**: only `http` and `https` are accepted; `file:`, `data:` and `javascript:` must be rejected.
- **Tauri IPC surface**: command argument validation, capability or permission bypass, weak CSP, webview injection.
- **Malicious servers**: oversized headers, slow streams, content encoding abuse.
- **Hash verification bypass** or silent file corruption.
- **Unsafe file operations** (delete, reveal, open) or leaking local paths.
- **Dependency vulnerabilities**: include the affected crate or npm package.

Out of scope: issues that require an already compromised machine or account, social engineering, denial of service caused by intentionally huge downloads, and problems in third-party servers you chose to download from.
