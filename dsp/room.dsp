import("stdfaust.lib");
decay = hslider("decay",1.5,0.3,5,0.01);
process = re.jpverb(decay,0.3,0.65,0.75,0.15,0.4,1,1,0.65,250,4500);
