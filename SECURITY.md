# Security

Cadence handles your voice and what you type, so security reports matter.

**Report a vulnerability privately** through GitHub: the Security tab, then
"Report a vulnerability" (https://github.com/danielcuesta007/cadence/security/advisories/new).
Please don't open a public issue for security problems.

Include the Cadence version (menu bar, About), your macOS version, and steps to reproduce.
Use synthetic audio and text; never send real transcripts, recordings or keys.

What's in scope: anything that could send audio or text off the machine, weaken the
encrypted history (SQLCipher), insert text into the wrong app, or bypass the frontmost-app
guard. Published releases are checked by SHA-256 in the installer and Homebrew cask.
