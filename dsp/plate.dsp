import("stdfaust.lib");
decay = hslider("decay",0.7,0.1,0.97,0.01);
process = re.dattorro_rev(200,0.75,0.75,0.625,decay,0.7,0.5,0.25);
