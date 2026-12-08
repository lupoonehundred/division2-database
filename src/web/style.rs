pub const JS: &str = r##"
const $=(s,r=document)=>r.querySelector(s), $$=(s,r=document)=>[...r.querySelectorAll(s)];
// "/" focuses global search
addEventListener('keydown',e=>{if(e.key==='/'&&!/INPUT|TEXTAREA/.test(document.activeElement.tagName)){e.preventDefault();$('header input').focus();}
  if(e.key==='Escape')$('#zoom').classList.remove('on');});
// whole-row navigation
document.addEventListener('click',e=>{const tr=e.target.closest('tr[data-href]');if(tr&&!e.target.closest('a'))location=tr.dataset.href;});
// image zoom
$$('img.zoomable').forEach(i=>i.addEventListener('click',()=>{const z=$('#zoom');z.innerHTML='<img src="'+i.src+'">';z.classList.add('on');}));
$('#zoom').addEventListener('click',()=>$('#zoom').classList.remove('on'));
// sortable tables
$$('table.sortable').forEach(t=>{
  t.tHead.querySelectorAll('th').forEach((th,i)=>th.addEventListener('click',()=>{
    const dir=th.dataset.dir==='asc'?'desc':'asc';
    t.tHead.querySelectorAll('th').forEach(x=>delete x.dataset.dir);th.dataset.dir=dir;
    const rows=[...t.tBodies[0].rows],val=r=>r.cells[i].textContent.trim(),num=s=>parseFloat(s.replace(/,/g,''));
    rows.sort((a,b)=>{const x=val(a),y=val(b),nx=num(x),ny=num(y);const c=(!isNaN(nx)&&!isNaN(ny))?nx-ny:x.localeCompare(y);return dir==='asc'?c:-c;});
    rows.forEach(r=>t.tBodies[0].appendChild(r));}));
});
// live filter + chips for tables
(function(){
  const t=$('table.sortable'),inp=$('#live');if(!t||!inp)return;
  const chipCols=(t.dataset.chips||'').split(',').filter(x=>x!=='').map(Number);
  const active={};const holder=$('#chips');
  chipCols.forEach(c=>{
    const vals=[...new Set($$('tbody tr',t).map(r=>r.cells[c]?.dataset.v||r.cells[c]?.textContent.trim()).filter(Boolean))].sort();
    if(vals.length<2||vals.length>30)return;
    const row=document.createElement('div');row.className='chips';
    vals.forEach(v=>{const b=document.createElement('button');b.className='chip btnchip';b.textContent=v;b.onclick=()=>{
      active[c]=active[c]===v?null:v;$$('.btnchip',row).forEach(x=>x.classList.toggle('sel',active[c]===x.textContent));apply();};row.appendChild(b);});
    holder.appendChild(row);});
  function apply(){const q=inp.value.toLowerCase().split(/\s+/).filter(Boolean);let n=0;
    $$('tbody tr',t).forEach(r=>{const txt=r.textContent.toLowerCase();
      let ok=q.every(w=>txt.includes(w));
      for(const c in active){if(active[c]&&(r.cells[c]?.dataset.v||r.cells[c]?.textContent.trim())!==active[c])ok=false;}
      r.style.display=ok?'':'none';if(ok)n++;});$('#cnt').textContent=n;}
  const uq=new URLSearchParams(location.search).get('q');if(uq&&!inp.value)inp.value=uq;
  inp.addEventListener('input',apply);apply();
})();
// skill folds
(function(){const i=$('#live-details');if(!i)return;
  i.addEventListener('input',()=>{const q=i.value.toLowerCase();$$('.fold').forEach(f=>f.style.display=f.dataset.text.toLowerCase().includes(q)?'':'none');
    $$('.skillgrp').forEach(g=>g.style.display=$$('.fold',g).some(f=>f.style.display!=='none')?'':'none');});})();
// build cards: text + chips
(function(){const i=$('#live-cards');if(!i)return;
  const cards=$$('.bcard');const attrs=$('#cardchips').dataset.attrs.split(',');const active={};
  attrs.forEach(a=>{const vals=[...new Set(cards.map(c=>c.dataset[a]).filter(Boolean))].sort();if(vals.length<2)return;
    const row=document.createElement('div');row.className='chips';
    vals.forEach(v=>{const b=document.createElement('button');b.className='chip btnchip';b.textContent=v;b.onclick=()=>{
      active[a]=active[a]===v?null:v;$$('.btnchip',row).forEach(x=>x.classList.toggle('sel',active[a]===x.textContent));apply();};row.appendChild(b);});
    $('#cardchips').appendChild(row);});
  function apply(){const q=i.value.toLowerCase().split(/\s+/).filter(Boolean);let n=0;
    cards.forEach(c=>{const txt=(c.dataset.text+' '+(c.dataset.blob||'')).toLowerCase();let ok=q.every(w=>txt.includes(w));
      for(const a in active){if(active[a]&&c.dataset[a]!==active[a])ok=false;}c.style.display=ok?'':'none';if(ok)n++;});$('#cnt').textContent=n;}
  i.addEventListener('input',apply);})();
// recommended-weapons class chips
(function(){const chips=$$('#classchips .btnchip');if(!chips.length)return;
  chips.forEach(b=>b.onclick=()=>{const was=b.classList.contains('sel');chips.forEach(x=>x.classList.remove('sel'));
    $$('.rclass').forEach(s=>s.style.display=(!was&&s.dataset.class!==b.dataset.class)?'none':'');if(!was)b.classList.add('sel');});})();
"##;

pub const CSS: &str = r##"
:root{--bg:#0a0d13;--bg2:#0f131b;--panel:#151a24;--panel2:#1b2230;--line:#252d3d;--text:#dde2ec;--dim:#8793a8;--accent:#ff8a1f;--r:12px}
*{box-sizing:border-box}html{scroll-behavior:smooth}
body{margin:0;background:radial-gradient(1200px 500px at 70% -10%,#1d2434 0,transparent 60%),var(--bg);color:var(--text);
 font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Inter,system-ui,sans-serif;min-height:100vh}
a{color:inherit}
header{position:sticky;top:0;z-index:20;display:flex;gap:22px;align-items:center;padding:10px 26px;
 background:rgba(12,15,22,.88);backdrop-filter:blur(10px);border-bottom:1px solid var(--line)}
.brand{text-decoration:none;font-weight:800;letter-spacing:.14em;font-size:13px;white-space:nowrap}
.brand b{color:var(--accent)}.logo{color:var(--accent);margin-right:4px}
nav{display:flex;gap:4px;align-items:center}
nav .grp{position:relative}nav .grp>span,nav .solo{display:block;padding:7px 13px;border-radius:8px;color:var(--dim);cursor:pointer;text-decoration:none;font-weight:600;font-size:13px}
nav .grp:hover>span,nav .solo:hover,nav .grp.on>span,nav .solo.on{color:#fff;background:var(--panel2)}
nav .menu{display:none;position:absolute;top:100%;left:0;min-width:200px;padding:6px;margin-top:2px;background:var(--panel);border:1px solid var(--line);border-radius:10px;box-shadow:0 14px 40px #000a}
nav .grp:hover .menu,nav .grp:focus-within .menu{display:block}
nav .menu a{display:block;padding:8px 12px;border-radius:7px;text-decoration:none;color:var(--text)}
nav .menu a:hover{background:var(--panel2)}nav .menu a.on{color:var(--accent);font-weight:700}
header form{margin-left:auto;width:min(340px,30vw)}
input{width:100%;padding:9px 13px;background:var(--bg2);color:var(--text);border:1px solid var(--line);border-radius:9px;font:inherit}
input:focus{outline:2px solid color-mix(in srgb,var(--accent) 60%,transparent);border-color:var(--accent)}
main{padding:26px;max-width:1800px;margin:auto}
h1{margin:0 0 4px;font-size:28px;letter-spacing:-.01em}h2{margin:34px 0 10px;font-size:19px}h3{margin:20px 0 8px;font-size:13px;text-transform:uppercase;letter-spacing:.08em;color:var(--dim)}
h3.sub{color:var(--text);text-transform:none;letter-spacing:0;font-size:15px}
small{color:var(--dim);font-weight:400;font-size:12px}.intro{color:var(--dim);margin:2px 0 16px;max-width:900px}
.crumb{color:var(--dim);font-size:12px;margin-bottom:10px}.crumb a{text-decoration:none}.crumb a:hover{color:var(--accent)}
/* home */
.top{display:flex;gap:30px;align-items:flex-start;justify-content:space-between;flex-wrap:wrap}
.hero{display:block;padding:18px 24px;border-radius:var(--r);text-decoration:none;min-width:260px;background:linear-gradient(135deg,#ff8a1f33,#ff4d8d22);border:1px solid #ff8a1f55}
.hero .k{display:block;font-size:11px;letter-spacing:.14em;color:var(--accent);font-weight:700}.hero b{display:block;font-size:26px}.hero em{color:var(--dim);font-style:normal}
.legend{display:flex;gap:16px;flex-wrap:wrap;color:var(--dim);font-size:12px;margin-top:8px}.legend i{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px}
/* landing */
.landing{position:relative;padding:44px 0 10px;max-width:980px}
.landing .glow{position:absolute;top:-60px;left:-120px;width:min(1700px,100vw);height:420px;pointer-events:none;z-index:-1;background:radial-gradient(60% 70% at 25% 30%,#ff8a1f30,transparent 70%),radial-gradient(40% 60% at 80% 20%,#3f8cff22,transparent 70%)}
.pill{display:inline-flex;align-items:center;gap:9px;padding:5px 14px;border-radius:99px;font-size:12px;font-weight:700;letter-spacing:.06em;text-decoration:none;color:#ffc58a;background:#ff8a1f1c;border:1px solid #ff8a1f55}
.pill i{width:7px;height:7px;border-radius:50%;background:var(--accent);box-shadow:0 0 10px var(--accent)}
.landing h1{font-size:clamp(34px,5.2vw,60px);line-height:1.05;margin:18px 0 14px;letter-spacing:-.02em;color:#fff}
.landing h1 em{font-style:normal;background:linear-gradient(90deg,#ff8a1f,#ff4d8d);-webkit-background-clip:text;background-clip:text;color:transparent}
.lead{font-size:17px;color:var(--dim);max-width:680px;margin:0 0 22px}
.herosearch{display:flex;gap:10px;max-width:680px}.herosearch input{padding:15px 18px;font-size:16px;border-radius:12px;background:var(--panel);box-shadow:0 8px 30px #0008}
.herosearch button{padding:0 26px;border:0;border-radius:12px;background:var(--accent);color:#1a0e00;font:inherit;font-weight:800;cursor:pointer}.herosearch button:hover{filter:brightness(1.1)}
.tryrow{margin-top:12px;color:var(--dim);font-size:13px}.tryrow a{margin-left:10px;color:#ffc58a;text-decoration:none}.tryrow a:hover{text-decoration:underline}
.statstrip{display:flex;flex-wrap:wrap;gap:12px;margin-top:30px}
.statstrip a{display:flex;flex-direction:column;min-width:130px;padding:12px 18px;border-radius:12px;text-decoration:none;background:#151a24aa;border:1px solid var(--line)}
.statstrip a:hover{border-color:var(--accent)}.statstrip b{font-size:26px;color:#fff;line-height:1.1}.statstrip span{font-size:12px;color:var(--dim)}
.paths{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:16px;margin:34px 0 8px}
.paths a{display:block;padding:22px;border-radius:16px;text-decoration:none;background:linear-gradient(160deg,color-mix(in srgb,var(--tone) 16%,var(--panel)),var(--bg2));border:1px solid color-mix(in srgb,var(--tone) 35%,var(--line));transition:.15s}
.paths a:hover{transform:translateY(-3px);box-shadow:0 14px 36px color-mix(in srgb,var(--tone) 25%,transparent)}
.paths small{text-transform:uppercase;letter-spacing:.12em;font-size:11px;color:var(--tone)}.paths h3{margin:6px 0;font-size:21px;color:#fff;text-transform:none;letter-spacing:0}.paths p{margin:0;color:var(--dim);font-size:14px}
h2.sec{display:flex;justify-content:space-between;align-items:baseline;margin:38px 0 14px;font-size:20px;color:#fff}h2.sec a{font-size:13px;font-weight:500;color:var(--accent);text-decoration:none}
.freshrow{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:12px}
.fresh{display:flex;flex-direction:column;gap:3px;padding:14px 16px;border-radius:12px;text-decoration:none;background:var(--panel);border:1px solid var(--line);border-left:4px solid var(--tone)}
.fresh:hover{border-color:var(--tone)}.fresh small{text-transform:uppercase;letter-spacing:.1em;font-size:10px;color:var(--tone)}.fresh b{color:#fff;font-size:16px}.fresh em{font-style:normal;font-size:12px;color:var(--dim)}
.areas{display:grid;grid-template-columns:repeat(auto-fit,minmax(250px,1fr));gap:16px}
.area{padding:16px 18px;border-radius:14px;background:var(--panel);border:1px solid var(--line);border-top:3px solid var(--tone)}
.area h3{margin:0 0 8px;font-size:13px;color:var(--tone)}.area a{display:flex;justify-content:space-between;padding:7px 0;text-decoration:none;color:var(--text);border-top:1px solid #1c2331}.area a:hover span{color:var(--tone)}.area a b{color:var(--dim);font-weight:600}
.foot{margin:44px 0 10px;color:var(--dim);font-size:12.5px;max-width:820px}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(270px,1fr));gap:14px;margin-top:22px}
.cards.big{grid-template-columns:repeat(auto-fill,minmax(330px,1fr))}
.card{position:relative;display:block;padding:18px 18px 16px;border-radius:var(--r);text-decoration:none;background:linear-gradient(180deg,var(--panel),var(--bg2));
 border:1px solid var(--line);border-top:3px solid var(--tone,var(--accent));transition:.15s}
.card:hover{transform:translateY(-3px);border-color:var(--tone);box-shadow:0 10px 30px color-mix(in srgb,var(--tone) 22%,transparent)}
.card h3{margin:2px 0 6px;font-size:17px;color:#fff;text-transform:none;letter-spacing:0}.card p{margin:0;color:var(--dim);font-size:13px}
.card small{text-transform:uppercase;letter-spacing:.1em;font-size:10px;color:var(--tone)}
.card .n{position:absolute;top:12px;right:16px;font-weight:800;font-size:22px;color:var(--tone)}
.card .meta{display:flex;gap:12px;flex-wrap:wrap;margin-top:12px;color:var(--text);font-size:12px}
/* toolbar + chips */
.toolbar{display:flex;gap:14px;align-items:center;margin:6px 0 10px;max-width:760px}.count{color:var(--dim);white-space:nowrap}.count b{color:var(--text)}
.chips{display:flex;flex-wrap:wrap;gap:6px;margin:6px 0}.chips.big{margin:12px 0 4px}
.chip{display:inline-flex;align-items:center;gap:4px;padding:3px 11px;border-radius:99px;background:var(--panel2);border:1px solid var(--line);font-size:12px;color:var(--text);text-decoration:none}
a.chip.link{border-color:#ff8a1f66;color:#ffc58a}a.chip.link:hover{background:#ff8a1f22}
.btnchip{cursor:pointer;font:inherit;font-size:12px}
#classchips .btnchip{border-color:color-mix(in srgb,var(--tone) 60%,transparent);color:var(--tone);font-weight:600}.btnchip:hover{border-color:var(--tone,var(--accent))}
.btnchip.sel{background:var(--tone,var(--accent));color:#111;border-color:transparent;font-weight:700}
.x{font-style:normal;color:var(--dim);font-size:11px;margin-left:3px}
/* tables */
.wrap{overflow:auto;border:1px solid var(--line);border-radius:var(--r);max-height:calc(100vh - 260px);background:var(--bg2)}
.wrap.short{max-height:none}
table{border-collapse:collapse;width:100%}
th{position:sticky;top:0;z-index:2;background:var(--panel2);text-align:left;padding:9px 12px;cursor:pointer;white-space:nowrap;border-bottom:1px solid var(--line);
 font-size:11px;text-transform:uppercase;letter-spacing:.07em;color:var(--dim)}
th[data-dir=asc]::after{content:" ▲"}th[data-dir=desc]::after{content:" ▼"}
td{padding:8px 12px;border-bottom:1px solid #1c2331;vertical-align:top;min-width:64px;max-width:360px}
tr[style*="--tone"] td:first-child{box-shadow:inset 4px 0 0 var(--tone)}
tr[data-href]{cursor:pointer}tr:hover td{background:color-mix(in srgb,var(--tone,#fff) 8%,var(--bg2))}
td.key{font-weight:700;color:#fff;white-space:nowrap}td.key a{text-decoration:none}td.key a:hover{color:var(--tone,var(--accent))}
td.clip{font-size:13px;color:#c5ccda}td.clip{display:table-cell}
td.clip{max-height:4.6em}
th.num,td.num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
/* gear sets: wide, wrapped, evenly spaced columns */
table.t-gearsets{table-layout:fixed;min-width:1900px}
table.t-gearsets td div{margin:0 0 5px}table.t-gearsets b.tn{display:block;color:#fff;margin-bottom:6px;font-size:13.5px}
table.t-gearsets td{max-width:none;min-width:0;white-space:normal;word-break:break-word;line-height:1.5;font-size:13px;color:#c5ccda;padding:12px 16px}
table.t-gearsets th{padding:11px 16px}
table.t-gearsets td.key{font-size:14px;color:#fff;white-space:normal}
table.t-gearsets th:nth-child(1){width:160px}table.t-gearsets th:nth-child(2){width:150px}
table.t-gearsets th:nth-child(3),table.t-gearsets th:nth-child(4){width:200px}table.t-gearsets th:nth-child(5){width:340px}
table.t-gearsets th:nth-child(6),table.t-gearsets th:nth-child(7){width:240px}table.t-gearsets th:nth-child(8){width:230px}
table.t-gearsets th:nth-child(9){width:150px}
.il{color:#ffc58a;text-decoration:none;font-weight:600}.il:hover{text-decoration:underline}
.badge{display:inline-block;padding:2px 10px;border-radius:99px;font-size:11px;font-weight:700;letter-spacing:.03em;color:var(--tone);background:color-mix(in srgb,var(--tone) 16%,transparent);border:1px solid color-mix(in srgb,var(--tone) 50%,transparent);margin:0 6px 4px 0}
.badge.web{--tone:#6dd3ff;color:#6dd3ff;background:#6dd3ff18;border:1px solid #6dd3ff55}.badge a{text-decoration:underline}
.inl{padding:1px 9px;border-radius:99px;font-size:12px;color:var(--tone);background:color-mix(in srgb,var(--tone) 16%,transparent);margin-right:4px}
/* detail */
.detail{padding:22px;border-radius:var(--r);background:linear-gradient(180deg,var(--panel),var(--bg2));border:1px solid var(--line);border-left:5px solid var(--tone)}
.dhead{display:flex;gap:18px;align-items:center;flex-wrap:wrap;margin-bottom:16px}.dhead h1{margin:0}
.badges{display:flex;flex-wrap:wrap}
.fields{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:12px 22px}
.field label{display:block;font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--dim);margin-bottom:2px}
.field.wide{grid-column:1/-1}.field div{color:#e6eaf3}
.stats{display:flex;flex-wrap:wrap;gap:10px}.statcard{display:block;text-decoration:none;min-width:110px;padding:10px 14px;border-radius:10px;background:var(--panel);border:1px solid var(--line)}
.statcard b{display:block;font-size:17px;color:#fff}.statcard small{text-transform:uppercase;letter-spacing:.08em;font-size:10px}
a.statcard:hover{border-color:var(--accent)}
.perks{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:10px}
.perk{padding:12px 14px;border-radius:10px;background:var(--panel);border:1px solid var(--line);border-left:3px solid var(--tone,var(--accent))}
.perk b{color:#fff}.perk p{margin:4px 0 0;color:#b9c1d1;font-size:13px}
.note{padding:14px 18px;border-radius:var(--r);background:var(--panel);border:1px solid var(--line);border-left:3px solid var(--accent);margin:12px 0;white-space:pre-line;color:#c5ccda}
.note p{margin:6px 0 0;white-space:pre-line}.note summary{cursor:pointer;font-weight:700;color:#fff}
.btn{display:inline-block;padding:8px 14px;border-radius:9px;background:var(--panel2);border:1px solid var(--line);text-decoration:none;font-weight:600}.btn:hover{border-color:var(--accent)}
.fine{color:var(--dim);font-size:12px}
/* builds */
.gallery{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:14px;margin-top:10px}
.gallery.big{grid-template-columns:repeat(auto-fill,minmax(300px,1fr))}
.bcard{display:block;border-radius:var(--r);overflow:hidden;text-decoration:none;background:var(--panel);border:1px solid var(--line);transition:.15s}
.bcard:hover{transform:translateY(-3px);border-color:var(--accent);box-shadow:0 12px 30px #0008}
.thumb{position:relative;aspect-ratio:16/9;background:#000;overflow:hidden}.thumb img{width:100%;height:100%;object-fit:cover;display:block}
.thumb .code{position:absolute;left:8px;top:8px;padding:2px 8px;border-radius:6px;background:#000b;font-size:11px;font-weight:700;color:var(--accent)}
.nopic .thumb{display:flex;align-items:center;justify-content:center;font-size:34px;color:var(--dim);background:var(--bg2)}
.bt{padding:10px 12px}.bt b{display:block;font-size:13px;color:#fff;margin-bottom:6px}.tags{display:flex;flex-wrap:wrap}
.bsplit{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(320px,1fr);gap:24px;margin-top:16px;align-items:start}
@media(max-width:1100px){.bsplit{grid-template-columns:1fr}header{flex-wrap:wrap}header form{width:100%;margin:0}}
.bimg img{width:100%;border-radius:var(--r);border:1px solid var(--line);cursor:zoom-in;display:block}
.bside{background:var(--panel);border:1px solid var(--line);border-radius:var(--r);padding:6px 20px 18px}
.line{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:5px 0}.slot{min-width:74px;color:var(--dim);font-size:12px}
.attr{display:inline-block;margin:2px 4px 2px 0;padding:1px 8px;border-radius:5px;font-size:12px;color:var(--tone);background:color-mix(in srgb,var(--tone) 14%,transparent)}
.pn{display:flex;gap:10px;margin:10px 0}.pn a{padding:5px 12px;border-radius:8px;background:var(--panel2);border:1px solid var(--line);text-decoration:none;font-size:13px}.pn a:hover{border-color:var(--accent)}
#zoom{display:none;position:fixed;inset:0;z-index:100;background:#000e;align-items:center;justify-content:center;cursor:zoom-out}
#zoom.on{display:flex}#zoom img{max-width:96vw;max-height:96vh;border-radius:8px}
.cat h2{margin-top:30px;color:var(--accent)}
/* skills */
.skillgrp h2{padding-left:10px;border-left:4px solid var(--tone)}
.fold{margin:6px 0}.fold summary{cursor:pointer;padding:9px 14px;background:var(--panel);border:1px solid var(--line);border-radius:9px;font-weight:600}
.fold[open] summary,.fold details[open] summary{border-color:var(--accent)}.fold .wrap{margin-top:6px}
/* recommended weapons */
.rclass h2{padding-left:10px;border-left:4px solid var(--tone)}
.wcards{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px;margin-top:12px}
.wcard{padding:12px;border-radius:10px;background:var(--panel);border:1px solid var(--line);border-top:3px solid var(--tone)}
.wcard h4{margin:0 0 8px;font-size:15px;color:#fff}.wcard h4 a{text-decoration:none}.wcard h4 a:hover{color:var(--tone)}
.r{display:block;margin:3px 0;padding:2px 9px;border-radius:5px;font-size:12px}span.r{display:inline-block;margin:0 4px}
.r.great{background:#274e13;color:#d6ffb8}.r.good{background:#0c343d;color:#b8f1ff}.r.avg{background:#1c4587;color:#cfe0ff}
.r.bad{background:#660000;color:#ffc9c9}.r.note{background:#7f6000;color:#ffe9a8}.r:not(.great):not(.good):not(.avg):not(.bad):not(.note){color:#b9c1d1}
"##;
