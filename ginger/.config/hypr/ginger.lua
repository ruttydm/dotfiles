-- Ginger dev boxes. bindings.lua loads this with require("hypr.ginger")
-- (install.sh adds that line). Super+Alt+R/P/T/D/M were free in Omarchy's defaults.
o.bind("SUPER + ALT + R", "Terminal on rz", "omarchy-launch-terminal rz")
o.bind("SUPER + ALT + P", "Terminal on pi", "omarchy-launch-terminal rpi")
o.bind("SUPER + ALT + T", "T3 on rz", "t3o rz")
-- Recent projects and box CPU/RAM charts: the ruttydm.ginger overlay (omarchy package).
o.bind("SUPER + ALT + D", "Ginger projects", "omarchy-shell shell toggle ruttydm.ginger '{}'")
-- Personal portfolio: the ruttydm.rfinance overlay, installed from ginger-hq (apps/rfinance).
o.bind("SUPER + ALT + M", "RFinance", "omarchy-shell shell toggle ruttydm.rfinance '{}'")

-- The private installer owns the launcher. Machines without it keep their own Super+B.
local dashboard = os.getenv("HOME") .. "/.local/bin/bwb-dashboard"
local installed = io.open(dashboard, "r")
if installed then
  installed:close()
  o.bind("SUPER + B", "Bowerbird dashboard", dashboard .. " toggle")
  o.exec_on_start(dashboard .. " login")
end
