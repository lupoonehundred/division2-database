//! Proficiency checklist: styles and script. Progress is stored in the browser (localStorage),
//! so it works in the local server and in the static Cloudflare export alike.

pub const CSS: &str = r#"
.cl-top{display:flex;flex-wrap:wrap;gap:12px;align-items:center;margin:6px 0 18px}
.cl-sum{display:flex;gap:12px;flex-wrap:wrap}
.cl-sum div{min-width:130px;padding:10px 16px;border-radius:12px;background:var(--panel);border:1px solid var(--line)}
.cl-sum b{display:block;font-size:24px;color:#fff;line-height:1.15}.cl-sum span{font-size:12px;color:var(--dim)}
.cl-sp{flex:1}
.cl-btn{padding:8px 14px;border-radius:9px;border:1px solid var(--line);background:var(--panel2);color:var(--text);font:inherit;font-size:13px;cursor:pointer}
.cl-btn:hover{border-color:var(--accent)}.cl-btn.on{background:#ff8a1f22;border-color:var(--accent);color:#ffc58a}
.cl-btn.danger:hover{border-color:#ef4b3c;color:#ff8f84}
.cl-grp{margin:26px 0 8px;display:flex;align-items:baseline;gap:12px}.cl-grp h2{margin:0;font-size:18px;color:var(--tone)}.cl-grp small{color:var(--dim)}
.cl-row{display:grid;grid-template-columns:minmax(150px,1fr) 190px 130px minmax(120px,1.3fr) 84px minmax(150px,1.1fr) 24px;gap:12px;align-items:center;
  padding:10px 14px;margin-bottom:8px;border-radius:12px;background:var(--panel);border:1px solid var(--line);border-left:4px solid var(--tone)}
.cl-row.done{opacity:.62;border-left-color:#3fb950}
.cl-row .nm{font-weight:700;color:#fff;text-decoration:none}.cl-row .nm:hover{color:var(--tone)}
.cl-row label{display:flex;align-items:center;gap:6px;font-size:11px;color:var(--dim);text-transform:uppercase;letter-spacing:.06em}
.cl-row input[type=number]{width:62px;flex:none;padding:6px 8px;text-align:center;font-size:14px;border-radius:8px}
.cl-row input.note{padding:6px 10px;font-size:13px}
.cl-step{display:flex;align-items:center;gap:4px}
.cl-step button{width:24px;height:30px;border-radius:7px;border:1px solid var(--line);background:var(--panel2);color:var(--text);cursor:pointer;font-size:15px;line-height:1}
.cl-step button:hover{border-color:var(--tone)}
.cl-bar{height:9px;border-radius:99px;background:#1c2331;overflow:hidden}.cl-bar i{display:block;height:100%;width:0;background:var(--tone);transition:width .2s}
.cl-row.done .cl-bar i{background:#3fb950}
.cl-left{font-size:12px;color:var(--dim);text-align:right;white-space:nowrap}.cl-left b{color:#fff}
.cl-del{border:0;background:none;color:var(--dim);cursor:pointer;font-size:16px}.cl-del:hover{color:#ef4b3c}
.cl-add{display:flex;gap:10px;flex-wrap:wrap;margin-top:26px;padding-top:18px;border-top:1px solid var(--line);align-items:center}
.cl-add input,.cl-add select{width:auto;min-width:180px}
.cl-hint{color:var(--dim);font-size:12.5px;margin-top:20px;max-width:780px}
@media(max-width:900px){.cl-row{grid-template-columns:1fr 1fr}.cl-row .nm,.cl-row .cl-bar,.cl-row .note{grid-column:1/-1}}
"#;

pub const JS: &str = r#"
(function(){
const KEY='d2-proficiency-v1',$=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)];
let st;try{st=JSON.parse(localStorage.getItem(KEY))||{}}catch(e){st={}}
st.rows=st.rows||{};st.custom=st.custom||[];st.cap=st.cap||30;st.filter=st.filter||'all';
const save=()=>localStorage.setItem(KEY,JSON.stringify(st));
const get=id=>st.rows[id]||(st.rows[id]={lvl:0,tgt:st.cap,note:''});
const tones={Weapons:'#ef4b3c',Skills:'#f2c230',Armor:'#3f8cff',Custom:'#8b97ad'};
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));

// custom rows are rendered client-side into their own group
function renderCustom(){
  const box=$('#cl-custom');box.innerHTML='';
  st.custom.forEach(c=>box.appendChild(mk(c.id,c.name,null,tones.Custom,true)));
  $('#cl-custom-grp').style.display=st.custom.length?'':'none';
}
function mk(id,name,href,tone,custom){
  const r=document.createElement('div');r.className='cl-row';r.dataset.id=id;r.style.setProperty('--tone',tone);
  r.innerHTML=(href?'<a class="nm" href="'+href+'">'+esc(name)+'</a>':'<span class="nm">'+esc(name)+'</span>')
   +'<label>Level <span class="cl-step"><button data-d="-1">−</button><input type="number" class="lvl" min="0"><button data-d="1">+</button></span></label>'
   +'<label>Target <input type="number" class="tgt" min="0"></label>'
   +'<div class="cl-bar"><i></i></div><div class="cl-left"></div>'
   +'<input class="note" placeholder="Note (e.g. needs 2 more weapon kills)">'
   +(custom?'<button class="cl-del" title="Remove">✕</button>':'<span></span>');
  return r;
}
function paint(r){
  const d=get(r.dataset.id),lvl=+d.lvl||0,tgt=+d.tgt||0,left=Math.max(0,tgt-lvl);
  r.querySelector('.lvl').value=lvl;r.querySelector('.tgt').value=tgt;r.querySelector('.note').value=d.note||'';
  r.querySelector('.cl-bar i').style.width=(tgt?Math.min(100,lvl/tgt*100):0)+'%';
  r.querySelector('.cl-left').innerHTML=left?'<b>'+left+'</b> to go':'✔ done';
  r.classList.toggle('done',left===0&&tgt>0);
  r.style.display=(st.filter==='todo'&&r.classList.contains('done'))||(st.filter==='done'&&!r.classList.contains('done'))?'none':'';
}
function summary(){
  const rows=$$('.cl-row');let done=0,togo=0;
  rows.forEach(r=>{const d=get(r.dataset.id),left=Math.max(0,(+d.tgt||0)-(+d.lvl||0));if(left===0&&+d.tgt>0)done++;togo+=left;});
  $('#s-done').textContent=done+' / '+rows.length;$('#s-left').textContent=togo;
  const next=rows.filter(r=>!r.classList.contains('done')).map(r=>({n:r.querySelector('.nm').textContent,l:Math.max(0,(+get(r.dataset.id).tgt||0)-(+get(r.dataset.id).lvl||0))})).sort((a,b)=>a.l-b.l)[0];
  $('#s-next').textContent=next?next.n+' ('+next.l+')':'—';
  $$('.cl-grp').forEach(g=>{const sec=g.nextElementSibling;if(!sec)return;const rs=[...sec.querySelectorAll('.cl-row')];
    const c=g.querySelector('small');if(c)c.textContent=rs.filter(r=>r.classList.contains('done')).length+' of '+rs.length+' at target';});
  $$('.cl-btn[data-f]').forEach(b=>b.classList.toggle('on',b.dataset.f===st.filter));
}
function all(){$$('.cl-row').forEach(paint);summary();}
function setup(){
  renderCustom();
  all();
}
document.addEventListener('input',e=>{
  const r=e.target.closest('.cl-row');if(!r)return;const d=get(r.dataset.id);
  if(e.target.classList.contains('lvl'))d.lvl=Math.max(0,+e.target.value||0);
  else if(e.target.classList.contains('tgt'))d.tgt=Math.max(0,+e.target.value||0);
  else if(e.target.classList.contains('note')){d.note=e.target.value;save();return;}
  save();paint(r);summary();
});
document.addEventListener('click',e=>{
  const t=e.target;
  if(t.matches('.cl-step button')){const r=t.closest('.cl-row'),d=get(r.dataset.id);d.lvl=Math.max(0,(+d.lvl||0)+(+t.dataset.d));save();paint(r);summary();}
  else if(t.matches('.cl-del')){const id=t.closest('.cl-row').dataset.id;st.custom=st.custom.filter(c=>c.id!==id);delete st.rows[id];save();setup();}
  else if(t.matches('.cl-btn[data-f]')){st.filter=t.dataset.f;save();all();}
  else if(t.id==='cl-alltgt'){const v=+prompt('Set every target to which level?',st.cap);if(v>=0&&!isNaN(v)){st.cap=v;$$('.cl-row').forEach(r=>get(r.dataset.id).tgt=v);save();all();}}
  else if(t.id==='cl-reset'){if(confirm('Reset all levels, targets and notes?')){st={rows:{},custom:[],cap:30,filter:'all'};save();setup();}}
  else if(t.id==='cl-export'){const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(st,null,1)],{type:'application/json'}));a.download='division2-proficiency.json';a.click();}
  else if(t.id==='cl-import'){$('#cl-file').click();}
  else if(t.id==='cl-addbtn'){const n=$('#cl-name').value.trim();if(!n)return;st.custom.push({id:'c:'+Date.now(),name:n});$('#cl-name').value='';save();setup();}
});
$('#cl-file').addEventListener('change',async e=>{
  try{const j=JSON.parse(await e.target.files[0].text());if(!j.rows)throw 0;st=Object.assign({rows:{},custom:[],cap:30,filter:'all'},j);save();setup();}catch(x){alert('That file is not a proficiency export.');}
});
setup();
})();
"#;
