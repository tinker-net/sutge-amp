// Renders captures with NeuralAmpModelerCore, the reference for `sutge parity`.
// Development tool only: nothing here is part of the amplifier.
// Usage: core_reference IN.f32 OUTDIR < list      (list lines: full|lite TAB capture)
// Prints the list `sutge parity` reads.
#include "NAM/get_dsp.h"
#include "NAM/slimmable.h"
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>
int main(int argc, char** argv) {
    if (argc != 3) return 2;
    std::ifstream f(argv[1], std::ios::binary);
    std::vector<char> raw((std::istreambuf_iterator<char>(f)), {});
    std::vector<float> x(raw.size() / 4), y(x.size());
    std::copy(raw.begin(), raw.begin() + x.size() * 4, reinterpret_cast<char*>(x.data()));
    std::string line;
    for (unsigned n = 0; std::getline(std::cin, line); ++n) {
        const auto size = line.substr(0, 4), path = line.substr(5);
        auto m = nam::get_dsp(std::filesystem::path(path));
        if (auto* s = dynamic_cast<nam::SlimmableModel*>(m.get())) s->SetSlimmableSize(size == "lite" ? 0. : 1.);
        m->Reset(48000, 64);
        for (size_t i = 0; i + 64 <= x.size(); i += 64) {
            float *in = &x[i], *out = &y[i];
            m->process(&in, &out, 64);
        }
        const auto out = std::string(argv[2]) + "/" + std::to_string(n) + ".f32";
        std::ofstream(out, std::ios::binary).write(reinterpret_cast<char*>(y.data()), y.size() * 4);
        std::cout << size << '\t' << path << '\t' << out << '\n';
    }
}
