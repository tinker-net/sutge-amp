import("stdfaust.lib");
hy = library("hysteresis.lib");
// Fixed explicit record/playback gain, no automatic level detection or NAM/IR calibration.
// Character changes the normalized magnetic drive; compensation uses the nominal
// linear slope of the material, not measured output or automatic normalization.
character = hslider("character",0.5,0,1,0.01) : si.smoo;
drive = 0.25 + 1.1*character;
process = _ * drive : hy.ja_hysteresis(380,720,0.015,380,0.85)
          : _ * (720.0/(0.85*380.0*drive)) : fi.highpass(1,12);
