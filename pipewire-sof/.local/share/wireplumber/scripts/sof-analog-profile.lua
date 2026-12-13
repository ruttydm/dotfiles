-- Intel SOF HDA (sof-hda-dsp) exposes Speaker and Headphones as mutually
-- exclusive profiles that share one analog PCM. HDMI is on both, so the
-- Headphones profile stays "available" with the jack unplugged and wins on
-- priority (10300 vs 10200). The Omarchy mixer then hides the unavailable
-- Headphones sink, and the Speaker sink is never created.
--
-- Pick analog profile from the headphone jack, ignoring HDMI.

cutils = require ("common-utils")
log = Log.open_topic ("s-device")

local SPEAKER_PROFILE = "HiFi (HDMI1, HDMI2, HDMI3, Mic1, Mic2, Speaker)"
local HEADPHONE_PROFILE = "HiFi (HDMI1, HDMI2, HDMI3, Headphones, Mic1, Mic2)"

local function is_sof_hda (device)
  local props = device.properties
  return props["alsa.card_name"] == "sof-hda-dsp"
      or props["alsa.driver_name"] == "snd_soc_skl_hda_dsp"
end

local function headphones_plugged (device)
  for p in device:iterate_params ("EnumRoute") do
    local route = cutils.parseParam (p, "EnumRoute")
    if route and route.name == "[Out] Headphones" then
      return route.available == "yes"
    end
  end
  return false
end

local function find_profile (device, name)
  for p in device:iterate_params ("EnumProfile") do
    local profile = cutils.parseParam (p, "EnumProfile")
    if profile and profile.name == name then
      return profile
    end
  end
  return nil
end

SimpleEventHook {
  name = "device/find-sof-analog-profile",
  before = {
    "device/find-stored-profile",
    "device/find-preferred-profile",
    "device/find-best-profile",
  },
  interests = {
    EventInterest {
      Constraint { "event.type", "=", "select-profile" },
    },
  },
  execute = function (event)
    if event:get_data ("selected-profile") then
      return
    end

    local device = event:get_subject ()
    if not is_sof_hda (device) then
      return
    end

    local want = headphones_plugged (device) and HEADPHONE_PROFILE or SPEAKER_PROFILE
    local profile = find_profile (device, want)
    if profile then
      log:info (device, "SOF analog profile -> " .. profile.name)
      event:set_data ("selected-profile", profile)
    end
  end
}:register ()

-- Jack plug/unplug updates EnumRoute, not EnumProfile (HDMI keeps both
-- profiles available). Re-run profile selection on those jack events.
SimpleEventHook {
  name = "device/select-sof-analog-profile-on-route",
  interests = {
    EventInterest {
      Constraint { "event.type", "=", "device-params-changed" },
      Constraint { "event.subject.param-id", "=", "EnumRoute" },
    },
  },
  execute = function (event)
    local device = event:get_subject ()
    if not is_sof_hda (device) then
      return
    end
    event:get_source ():call ("push-event", "select-profile", device, nil)
  end
}:register ()
