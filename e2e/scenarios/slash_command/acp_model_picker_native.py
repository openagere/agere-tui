"""`/agy model` opens the native bottom picker and steps directly into thinking levels."""

from e2e.app_server.scenario import Timeline, take_snapshot

env = {"AGERE_INPUT_GRACE_PERIOD_MS": "0", "AGERE_TYPING_GRACE_PERIOD_MS": "0"}
handshake = {
    "runtime/read": {
        "runtime": {
            "pluginCommands": [
                {
                    "name": "agy",
                    "description": "Plan with AGY",
                    "inputHint": "model [refresh | reset | <model>]",
                    "commandId": "agy:agy",
                    "revision": "test-revision",
                    "subcommands": [
                        {
                            "name": "model",
                            "description": "Choose model and thinking level",
                            "inputHint": "[refresh | reset | <model>]",
                        }
                    ],
                }
            ]
        }
    },
    "acp/models/read": {
        "adapter": "agy",
        "providerLabel": "AGY",
        "currentModel": "gemini-4-neon",
        "currentThoughtLevel": "high",
        "defaultModel": "gemini-4-neon",
        "cached": True,
        "models": [
            {
                "value": "gemini-4-neon",
                "name": "Gemini Neon",
                "defaultThoughtLevel": "high",
                "thoughtLevels": [
                    {"value": "low", "name": "Low"},
                    {"value": "high", "name": "High"},
                ],
            },
            {
                "value": "gemini-pro-orchestrator-neon",
                "name": "Orchestrator (Neon)",
                "thoughtLevels": [],
            },
        ],
    },
    "acp/models/update": {
        "adapter": "agy",
        "providerLabel": "AGY",
        "model": "gemini-pro-orchestrator-neon",
        "summary": "AGY model: gemini-pro-orchestrator-neon · thinking: adapter default · Saved.",
        "message": "saved",
    },
}

timeline: Timeline = [
    "/agy model\r",
    take_snapshot("models"),
    "\r",
    take_snapshot("thinking"),
    "\x1b",
    "\x1b[B",
    "\r",
]
screen_contains = ["AGY model: gemini-pro-orchestrator-neon"]
screen_excludes = ["Asking", "Generating", "Opening ACP session"]
request_methods = frozenset({"acp/models/read", "acp/models/update"})
