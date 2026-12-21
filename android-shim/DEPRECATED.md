# Deprecated

`android-shim/` is the old Java shim (`Server.java`) from before the embedded
`box-agent` existed. It is kept for one release for regression comparison only
and will be removed afterwards, together with the `legacy-shim` opt-in feature.

Use the current agent instead: `box-adb device upgrade-agent <serial>` deploys
the embedded agent, and `box-adb device ...` / `box-mirror` talk to it.
