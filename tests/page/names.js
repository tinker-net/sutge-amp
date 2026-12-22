// How the page reads the name of every file, to see that a change leaves it alone:
//   node tests/page/names.js assets/web.html http://localhost:PORT > before.txt
const {W,sleep}=require("./dom.js");(async()=>{await sleep(1500);
console.log(require("vm").runInContext(`state.files.map(f=>{const e=catalogEntry(f);return JSON.stringify([f,identifyCapture(f),smartName(f),e,e.ir?irDisplay(e):namVariantDisplay(e)])}).join("\\n")+"\\n"+JSON.stringify(catalogGroups(state.files.map(catalogEntry)).map(g=>[g.key,g.title,g.vendor,g.speaker,g.entries.length]))`,W));process.exit(0);})();
