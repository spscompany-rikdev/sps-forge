---
name: security_audit
description: Audit commands, paths, dependencies, and IPC boundaries against SPS Forge safety rules.
---
# Security Audit Skill
- Block destructive host commands (`rm -rf /`, `del /s /q`, `format`, `sudo`, etc.) in all permission modes.
- Reject path traversal (`..`) and unapproved absolute paths outside the sandbox.
- Never touch user files unless explicitly uploaded to the chat.
- Keep signing private keys out of version control.
