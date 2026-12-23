# Native acceptance helpers (QA only)

Do not publish these files as part of the site. These are exact test harnesses used in native PC acceptance on 23 December. Renderer, Bridge, and user settings remain unchanged.

* `test_native_hardware_acceptance.cjs`: manifest and full-native gates, direct actual GPUAdapter.requestDevice observation and independent CDP GPU identification.
* `test_native_replay_wide.cjs`: controlled replay of local sanitized telemetry, same wide camera. Validated R51 exact candidate and baseline.
* `test_native_replay_director.cjs`: same replay using automatic director, visibility guard. A hidden or stalled window is an invalid sample, not a renderer regression. Move only the isolated target to front before boot if required, after user is ready.

Local replay file is never committed: do not upload audio, track names, paths or real user packet captures. Controlled replay is not uncontrolled live acceptance. Run exact manifest-verified assets only.
