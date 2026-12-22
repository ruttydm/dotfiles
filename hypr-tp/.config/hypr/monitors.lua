-- Scale, resolution and arrangement are set from the monitor panel in the top
-- bar, as are refresh rate and rotation, and saved for each monitor in
-- ~/.local/state/omarchy/monitors/settings. This file is for what the panel
-- doesn't cover, and it loads after Omarchy's defaults. A choice made in the
-- panel still wins for that monitor, unless the panel's choices are switched
-- off below.
--
-- See https://wiki.hypr.land/Configuring/Basics/Monitors/
-- List current monitors and supported resolutions with: hyprctl monitors all

-- Ignore the monitor panel's saved choices, so this file alone sets every
-- monitor, such as to keep the same setup in your dotfiles across machines.
-- The panel's changes then last only until Hyprland reloads. With the panel
-- off, match a monitor by its description rather than the port it's in:
-- hl.monitor({ output = "desc:Dell Inc. DELL U2723QE", mode = "preferred", position = "auto", scale = 1.5 })
-- omarchy_monitor_panel_settings = false

-- Scale every monitor without a choice of its own (Omarchy picks "auto").
-- hl.monitor({ output = "", mode = "preferred", position = "auto", scale = 1.6 })

-- GTK and XWayland scale, a whole number (Omarchy sets 2 until a scale is
-- chosen in the panel, then follows the lowest monitor scale).
-- hl.env("GDK_SCALE", "1")

-- Keep a monitor off, such as the phantom output an Apple 6K XDR can show.
-- hl.monitor({ output = "DP-3", disabled = true })

-- Run a mode the panel doesn't offer: a resolution below 1080p or of another
-- shape, a fast rate at a resolution other than the current one, or a scale
-- outside its presets.
-- hl.monitor({ output = "DP-2", mode = "2560x1440@144", position = "auto", scale = 1.5 })

-- 10-bit color.
-- hl.monitor({ output = "DP-2", mode = "preferred", position = "auto", scale = 1, bitdepth = 10 })

-- Variable refresh rate (0 = off, 1 = always, 2 = fullscreen only, 3 = fullscreen games/video).
-- hl.config({ misc = { vrr = 2 } })

-- Kept from your earlier monitors.lua, which is saved as monitors.lua.bak.1796551350.
--
-- Docked layout (physical left → right):
--   HDMI Philips 248E9Q  |  USB-C Dell P2720DC (primary)  |  laptop
-- Coordinate origin is the Dell so it is the XWayland/GTK primary.
-- Externals stay at scale 1; the 14" 1920x1200 panel stays at 1.25.

hl.env("GDK_SCALE", "1")

local function connected(name)
  local monitors = hl.get_monitors()
  for i = 1, #monitors do
    if monitors[i].name == name then
      return true
    end
  end
  return false
end

local function described(text)
  local monitors = hl.get_monitors()
  for i = 1, #monitors do
    if (monitors[i].description or ""):find(text, 1, true) then
      return monitors[i].name
    end
  end
  return nil
end

-- XREAL 1S glasses can enumerate on DP-2 too, so don't take DP-2 for the Dell.
local xreal = described("XREAL")
local hdmi = connected("HDMI-A-1")
local dell = connected("DP-2") and xreal ~= "DP-2"

if dell then
  -- Dell is the origin (primary). HDMI sits to its left.
  hl.monitor({ output = "DP-2", mode = "preferred", position = "0x0", scale = 1 })
  hl.monitor({
    output = "HDMI-A-1",
    mode = "preferred",
    position = hdmi and "-1920x0" or "0x0",
    scale = 1,
  })
else
  hl.monitor({ output = "DP-2", mode = "preferred", position = "0x0", scale = 1 })
  hl.monitor({ output = "HDMI-A-1", mode = "preferred", position = "0x0", scale = 1 })
end

local laptop_x = 0
if dell then
  laptop_x = 2560
elseif hdmi then
  laptop_x = 1920
end
hl.monitor({
  output = "eDP-1",
  mode = "preferred",
  position = laptop_x .. "x0",
  scale = 1.25,
})

-- XREAL 1S: 2D 1920x1200@120, same scale as the laptop, stacked directly above it.
if xreal then
  hl.monitor({
    output = "desc:Nreal XREAL 1S",
    mode = "1920x1200@120",
    position = laptop_x .. "x-960",
    scale = 1.25,
  })
end

if dell then
  hl.config({ cursor = { default_monitor = "DP-2" } })
  hl.workspace_rule({ workspace = "1", monitor = "DP-2", default = true })
else
  hl.config({ cursor = { default_monitor = "eDP-1" } })
end
