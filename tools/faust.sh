#!/usr/bin/env bash
# Regenerate src/dsp/faust from dsp/*.dsp. Only needed after editing those files.
set -euo pipefail
cd "$(dirname "$0")/../dsp"
for n in hall:Hall plate:Plate room:Room tape:Tape; do
  out=../src/dsp/faust/${n%:*}.rs
  faust -lang rust -I . -cn "${n#*:}" "${n%:*}.dsp" -o "$out"
  # The library descriptions stay in the .dsp sources; here they are dead weight.
  python3 -I - "$out" <<'P'
import re, sys
p = sys.argv[1]; s = open(p).read()
s = re.sub(r"\tpub fn metadata\(&self, m: &mut dyn Meta\) \{.*?\n\t\}\n", "", s, flags=re.S)
s = re.sub(r"\npub trait .*", "", s) if "pub trait FaustDsp" in s else s
s = re.sub(r"\nimpl FaustDsp for .*", "\n", s, flags=re.S)
s = re.sub(r"\t(pub )?fn build_user_interface(_static)?\(.*?\n\t\}\n", "", s, flags=re.S)
open(p, "w").write(s)
P
done
