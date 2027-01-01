"""The banner whale plays one full round at startup, then rests until clicked."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, advance, take_snapshot

# The fixture's handshake seeds the startup config taken from `runtime/read`
# with the banner animation disabled; this scenario watches the whale swim, so
# it pins the seed back to the animation being enabled.
handshake = {
    "runtime/read": {"runtime": {"config": {"disableWelcomeBannerAnimation": False}}}
}

# A left click at 0-based column 3, row 2: inside the whale's 3 braille rows next to the info.
_CLICK = "\x1b[<0;4;3M\x1b[<0;4;3m"

# The round is a pure function of the scripted UI time, so the snapshots pin the poses.
keep_braille = True

# The round is 24 frames of 110 ms (2640 ms); 1000 + 3400 ms covers it.
# The poses matter: mid-round snapshots differ from the resting start pose.
timeline: Timeline = [
    advance(1000),
    take_snapshot(),  # mid-startup round: the tail mid-wave
    advance(3400),
    take_snapshot(),  # the startup round completed, the whale rests at its start pose
    advance(21000),
    take_snapshot(),  # long after, the whale still rests at the same pose
    _CLICK,
    take_snapshot(),  # a plain click on the whale replays the round
    advance(1000),
    take_snapshot(),  # mid-replay, an animated pose again
    advance(3200),
    take_snapshot(),  # the replay completed, the whale rests
    advance(2000),
    take_snapshot(),  # still resting
]
