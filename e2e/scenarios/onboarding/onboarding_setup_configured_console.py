"""`--setup` with only console_base_url set: *Other* is preselected and prefilled, *Agere AI* asks first."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
exit_after_last_step = True
# The server derives the sign-in URLs from consoleBaseUrl when the config sets no browser-auth URL.
handshake = {
    "setup/status": {
        "provider": {
            "name": "agere",
            "apiBase": "https://api.agere.ai/v1",
            "apiKeyEnvVar": "AGERE_API_KEY",
            "browserAuthBaseUrl": "https://console.acme.internal",
            "browserAuthApiBaseUrl": "https://console.acme.internal/api",
            "browserAuthAllowOriginRewrite": False,
        },
        "consoleBaseUrl": "https://console.acme.internal",
        "signInUrlsDerived": True,
        "agereBaseUrl": "https://chat.agere.ai",
        "activeModel": "agere-medium-3.5",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": True,
        "hasApiKey": False,
    }
}
request_methods = {"setup/status", "setup/store-credential", "setup/submit-choices"}

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\r",  # theme -> auth method
    "\r",
    take_snapshot(),  # auth: Launch browser -> sign-in target, *Other* preselected
    "\r",
    take_snapshot(),  # target: Other -> custom domain, prefilled with the console
    "\x1b",  # back to the sign-in target
    "\x1b[A\r",
    take_snapshot(),  # target: Agere AI -> the replace warning, no sign-in yet
    "\r",  # confirm: start the replayed sign-in on the Agere defaults
    "m",  # switch to the API key screen, cancelling the sign-in
    "test-key-123",  # the masked card fills and validates
    "\r",  # submit: the Agere defaults land through submit-choices, then exit
]
