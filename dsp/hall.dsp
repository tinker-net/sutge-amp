import("stdfaust.lib");
decay = hslider("decay",1.5,0.3,5,0.01);
process = re.zita_rev1_stereo(25,250,6500,decay,decay,48000);
