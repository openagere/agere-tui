"""Plugin subcommands open a submenu and show inline argument hints."""

from e2e.app_server.scenario import Timeline, take_snapshot

env = {"AGERE_INPUT_GRACE_PERIOD_MS": "0", "AGERE_TYPING_GRACE_PERIOD_MS": "0"}

handshake = {
    "runtime/read": {
        "runtime": {
            "pluginCommands": [
                {
                    "name": "agy",
                    "description": "Plan with AGY",
                    "inputHint": "plan <task> | model [refresh | reset | <model>]",
                    "commandId": "agy:agy",
                    "revision": "test-revision",
                    "subcommands": [
                        {
                            "name": "plan",
                            "description": "Read-only plan only",
                            "inputHint": "<task>",
                        },
                        {
                            "name": "model",
                            "description": "Choose model and thinking level",
                            "inputHint": "[refresh | reset | <model>]",
                        },
                        {
                            "name": "doctor",
                            "description": "Check launcher and protocol",
                        },
                    ],
                }
            ]
        }
    }
}

timeline: Timeline = [
    "/agy\t",
    take_snapshot("subcommands"),
    "mo\t",
    take_snapshot("model_hint"),
]
screen_contains = ["[refresh | reset | <model>]"]
