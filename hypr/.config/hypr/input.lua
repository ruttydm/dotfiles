-- Keep only your personal input overrides here. Uncommented settings below
-- replace Omarchy's defaults.

-- Keyboard layout and options.
-- See https://wiki.hypr.land/Configuring/Basics/Variables/#input
-- hl.config({
--   input = {
--     -- Use multiple keyboard layouts and switch between them with Left Alt + Right Alt.
--     kb_layout = "us,dk,eu",
--     kb_options = "compose:caps,shift:both_capslock_cancel,grp:alts_toggle",
--
--     -- Use a specific keyboard variant if needed (e.g. intl for international keyboards).
--     kb_variant = "intl",
--
--     -- Change speed of keyboard repeat.
--     repeat_rate = 40,
--     repeat_delay = 250,
--
--     -- Start with numlock on by default.
--     numlock_by_default = true,
--
--     -- Increase sensitivity for mouse/trackpad (default: 0).
--     sensitivity = 0.35,
--
--     -- Turn off mouse acceleration (default: adaptive).
--     accel_profile = "flat",
--
--     touchpad = {
--       -- Use natural (inverse) scrolling.
--       natural_scroll = true,
--
--       -- Use two-finger clicks for right-click instead of lower-right corner.
--       clickfinger_behavior = true,
--
--       -- Control the speed of your scrolling.
--       scroll_factor = 0.4,
--
--       -- Enable the touchpad while typing.
--       disable_while_typing = false,
--
--       -- Left-click-and-drag with three fingers.
--       drag_3fg = 1,
--     },
--   },
-- })

-- App-specific touchpad scroll speeds.
-- o.window("(Alacritty|kitty|foot)", { scroll_touchpad = 1.5 })
-- o.window("com.mitchellh.ghostty", { scroll_touchpad = 0.2 })

-- Omarchy default for Ghostty is scroll_touchpad = 0.2 (in the packaged
-- input.lua). Leave that in place; do not override it here.
-- o.window("com.mitchellh.ghostty", { scroll_touchpad = 1.5 })

-- Agent windows use --app-id=org.omarchy.agent, so they miss the
-- (Alacritty|kitty|foot) scroll_touchpad = 1.5 rule. Fullscreen TUIs also skip
-- the terminal's own scrollback multiplier. Leave unset so Hyprland uses the
-- global touchpad scroll_factor (Omarchy default 0.4).
-- o.window("org.omarchy.agent", { scroll_touchpad = 10 })

-- Three-finger horizontal swipe switches workspaces, same motion as macOS
-- Spaces: the desktop follows the fingers. Independent of natural_scroll,
-- which stays off (traditional two-finger scroll).
-- https://wiki.hypr.land/Configuring/Advanced-and-Cool/Gestures/
hl.config({
  gestures = {
    workspace_swipe_invert = false,
    workspace_swipe_create_new = false,
    -- Default commit is 150px of a perfectly horizontal swipe (300px at 50%).
    -- This Elan pad cannot do that, so a normal swipe snaps back.
    workspace_swipe_distance = 200,
    workspace_swipe_cancel_ratio = 0.25,
    workspace_swipe_min_speed_to_force = 15,
    workspace_swipe_direction_lock_threshold = 40,
  },
})
hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" })

-- Three-finger swipe up toggles the workspace overview. Swipe down only
-- closes it, so a downward swipe never opens the overlay. The overlay
-- appears when the swipe finishes. Hyprland does not stream the gesture
-- to the shell.
hl.gesture({
  fingers = 3,
  direction = "up",
  action = function()
    hl.exec_cmd("omarchy-shell shell toggle omarchy-overview")
  end,
})
hl.gesture({
  fingers = 3,
  direction = "down",
  action = function()
    hl.exec_cmd("omarchy-shell shell hide omarchy-overview")
  end,
})

-- Enable touchpad gestures for moving focus (helpful on scrolling layout).
-- hl.gesture({ fingers = 3, direction = "left", action = function() hl.dispatch(hl.dsp.focus({ direction = "l" })) end })
-- hl.gesture({ fingers = 3, direction = "right", action = function() hl.dispatch(hl.dsp.focus({ direction = "r" })) end })

-- MX Master 3S for Mac only. Keep stock DPI and Hyprland sensitivity;
-- flat accel is what stops flicks from flying. Do not set global
-- input.sensitivity — that would also change the trackpad, trackpoint,
-- and NuPhy.
hl.device({
  name = "logitech-mx-master-3s-for-mac",
  sensitivity = 0,
  accel_profile = "flat",
})
