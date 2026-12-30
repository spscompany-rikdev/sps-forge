---
name: desktop_automation
description: Safe step-by-step visual automation rules for Do Live VL mode (clicks, typing, scroll, hotkeys).
---
# Desktop Automation (Do Live)

- Always verify the target app and button visually before emitting `left_click`, `right_click`, `double_click`, or `middle_click`.
- Never type passwords, API keys, or banking credentials automatically.
- Stop immediately if the user presses `Esc`, clicks **Stop**, or switches modes on the floating bar.
- Prefer single, reversible actions and report every executed action in the live action log.
