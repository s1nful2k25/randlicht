'use strict';
const by=id=>document.getElementById(id);
const all=(sel,root=document)=>[...root.querySelectorAll(sel)];
const icon=(name,extra='')=>'<svg aria-hidden="true" class="i '+extra+'"><use href="#'+name+'"/></svg>';
const send=(action,config)=>window.ipc.postMessage(JSON.stringify({action,config,rev}));
const corners=['oben links','oben rechts','unten rechts','unten links'];
const sides=['oben','rechts','unten','links'];
const filters=[['fps','Zielrate',10,120,'FPS',60],['depth','Randtiefe',1,30,'%',7],['smooth','Glättung',0,95,'%',0],['cutoff','Schwarzschwelle',0,50,'',5]];
let cfg,screens,other,mode='',rev=0,dirty=false,noticeTimer,testTimer,hasSaved=false;
const names=['Allround','Gaming','Filme','Arbeiten'];
let defaults;
const profile=()=>cfg.profiles[cfg.active];
function profileView(){
  all('#profiles button').forEach((el,i)=>selected(el,cfg.active===i));
  by('profileTitle').textContent=names[cfg.active]+' anpassen';
  by('bars').checked=by('barsDialog').checked=profile().bars;
  drawFilters();
}
by('profiles').innerHTML=names.map((name,i)=>'<button>'+icon(['all','game','film','work'][i])+name+'</button>').join('');
all('#profiles button').forEach((el,i)=>el.onclick=()=>{
  if(i===cfg.active)return;
  if(valid() && cfg.host){message(valid(),true,4000);return;}
  const previousStatus=by('status').textContent;
  cfg.active=i;
  cfg.strips.forEach((s,k)=>s.level=profile().levels[k]);
  drawPanels();profileView();changed();by('status').textContent=previousStatus;
});
for(const id of ['bars','barsDialog'])by(id).onchange=e=>{
  profile().bars=by('bars').checked=by('barsDialog').checked=e.target.checked;changed();
};
by('autostart').onchange=e=>{
  e.target.disabled=true;
  window.ipc.postMessage(JSON.stringify({action:'startup',on:e.target.checked}));
};
const sum=s=>s.edges.reduce((a,b)=>a+b,0);
function message(text='',error=false,delay=0){
  clearTimeout(noticeTimer);
  const el=by('notice');el.hidden=!text;el.textContent=text;el.classList.toggle('error',error);
  if(delay)noticeTimer=setTimeout(()=>message(),delay);
}
function saveLabel(text,warn=false){
  by('savedLabel').textContent=text;
  by('saveState').classList.toggle('dirty',warn);
}
function selected(btn,yes){
  btn.classList.toggle('selected',yes);
  btn.setAttribute('aria-pressed',String(yes));
}
function valid(){
  if(!/^[a-zA-Z0-9.-]{1,253}$/.test(cfg.host))return 'WLED-Adresse eingeben';
  const invalid=document.querySelector('input:invalid');
  if(invalid)return (invalid.getAttribute('aria-label')||'Wert')+' prüfen';
  for(let i=0;i<cfg.strips.length;i++){
    const s=cfg.strips[i], n=sum(s);
    if(!(n>0&&n<=2048))return 'Ausgang '+(i+1)+' benötigt 1–2048 LEDs';
    if(s.shift<0||s.shift>=n)return 'Versatz bei Ausgang '+(i+1)+' prüfen';
    if(s.screen>screens.length)return 'Monitor für Ausgang '+(i+1)+' wählen';
  }
  return '';
}
function changed(){
  cfg.strips.forEach((s,i)=>profile().levels[i]=s.level);
  dirty=true;rev++;
  const why=valid();
  if(why){saveLabel(why,true);return;}
  saveLabel('Speichere …');
  send('save',cfg);
}
function lock(){
  all('.lock').forEach(el=>el.disabled=!!mode);
  all('#count button')[1].disabled=!!mode||screens.length<2;
  by('test').disabled=!!mode;
  const testing=mode==='bench'||mode==='test';
  by('settings').disabled=testing;by('bars').disabled=testing;
  all('#profiles button').forEach(b=>b.disabled=testing);
  by('defaults').disabled=testing;
  by('hint').textContent=mode?'Zum Ändern der Anordnung die Ausgabe stoppen.':'Ecke anklicken, um den Startpunkt zu setzen.';
  by('start').classList.toggle('on',!!mode);
  by('start').innerHTML=mode?icon('stop')+'Stoppen':icon('play')+'Live starten';
  by('status').classList.toggle('on',!!mode);
  by('status').textContent=({'live':'Startet …','test':'Lichttest','bench':'Messung'})[mode]||'Bereit';
}
function launch(action){
  if(mode){send('stop');by('status').textContent='Stoppt …';return;}
  const why=valid();
  if(why){message(why,true,4500);document.querySelector('input:invalid')?.focus();return;}
  mode=action;lock();message();
  if(mode==='test'){
    message('Lichttest · Ausgang 1 leuchtet rot'+(cfg.strips.length>1?', Ausgang 2 blau':'')+'.');
    testTimer=setTimeout(()=>message('Oben rot, rechts grün, unten blau, links gelb. Der weiße Punkt zeigt die Laufrichtung.'),3000);
  }
  if(mode==='bench')message('Fünf Sekunden lokale Messung ohne Netzwerkübertragung …');
  send(mode,cfg);
}
function reset(){clearTimeout(testTimer);mode='';lock();}
window.receive=m=>{
  if(m.event==='init'){
    cfg=m.config;screens=m.screens;hasSaved=m.saved;defaults=m.defaults;
    by('autostart').checked=m.autostart;
    by('saveState').title=m.path;
    by('host').value=cfg.host;
    drawPanels();profileView();
    saveLabel(hasSaved?'Lokal gespeichert · Randlicht.json':'WLED-Adresse eingeben',!hasSaved);
    if(valid()&&hasSaved)message(valid(),true);
  }else if(m.event==='startup'){
    by('autostart').checked=m.on;by('autostart').disabled=false;
    message(m.on?'Startet bei der Anmeldung im Hintergrund mit dem letzten Profil.':'Autostart deaktiviert.',false,4000);
  }else if(m.event==='saved'&&m.rev===rev){
    dirty=false;hasSaved=true;saveLabel('Lokal gespeichert · Randlicht.json');
  }else if(m.event==='status'){
    if(m.message==='active'){
      if(mode==='live'){
        by('status').textContent='Live';
        if(by('notice').dataset.retry==='yes'){message();by('notice').dataset.retry='';}
        if(m.screens && JSON.stringify(m.screens)!==JSON.stringify(screens)){screens=m.screens;drawPanels();by('status').textContent='Live';}
      }
    }
    else if(m.message==='sleep'){by('status').textContent='Standby';}
    else if(m.message==='reconnect'){by('status').textContent='Verbinde …';}
    else if(m.message.startsWith('retry:')){message(m.message.slice(6)+' · Neuer Versuch läuft …',true);by('notice').dataset.retry='yes';}
    else if(m.message.startsWith('warn:')){message(m.message.slice(5),true,9000);}
    else message(m.message,false,14000);
  }else if(m.event==='done'){
    if(mode!=='bench'||m.message)message();
    reset();
    if(m.message)message(m.message,true);
  }else if(m.event==='error'){
    if(!m.running)reset();
    if(dirty)saveLabel('Nicht gespeichert',true);
    message(m.message,true);
  }else if(m.event==='running'){mode=m.mode||'live';lock();if(mode==='live')by('status').textContent='Aktiv';}
};
by('host').oninput=e=>{
  cfg.host=e.target.value.trim();
  e.target.classList.toggle('bad',!/^[a-zA-Z0-9.-]{1,253}$/.test(cfg.host));
  changed();
};
by('test').onclick=()=>launch('test');
by('start').onclick=()=>launch('live');
by('bench').onclick=()=>{by('tuning').close();launch('bench');};
by('settings').onclick=()=>by('tuning').showModal();
by('done').onclick=by('closeDialog').onclick=()=>{
  if(by('filters').querySelector(':invalid')){by('filters').querySelector(':invalid').focus();return;}
  by('tuning').close();
};
by('defaults').onclick=()=>{
  const levels=profile().levels;
  cfg.profiles[cfg.active]={...defaults[cfg.active],levels};
  profileView();changed();
};
by('tuning').onclose=()=>{if(by('filters').querySelector(':invalid')){drawFilters();changed();}};
all('#count button').forEach((btn,i)=>btn.onclick=()=>{
  if(cfg.strips.length===i+1)return;
  if(i===0)other=cfg.strips.pop();
  else{
    const s=other||{...cfg.strips[0],edges:[...cfg.strips[0].edges]};
    if(s.screen===cfg.strips[0].screen||s.screen>screens.length)s.screen=cfg.strips[0].screen===1?2:1;
    s.level=profile().levels[1];cfg.strips.push(s);
  }
  drawPanels();changed();
});
function slider(label,min,max,value,unit,locked=false){
  const cls=locked?'class="lock"':'';
  return '<input type="range" aria-label="'+label+'" '+cls+' min="'+min+'" max="'+max+'" value="'+value+'"><div class="unit"><input required type="number" aria-label="'+label+'" '+cls+' min="'+min+'" max="'+max+'" value="'+value+'">'+unit+'</div>';
}
function linkSlider(root,fn){
  const [range,num]=all('input',root);
  const paint=()=>range.style.setProperty('--fill',100*(range.value-range.min)/(range.max-range.min)+'%');
  paint();
  range.oninput=()=>{num.value=range.value;paint();fn(+num.value);changed();};
  num.oninput=()=>{if(num.validity.valid){range.value=num.value;paint();fn(+num.value);}changed();};
}
function drawFilters(){
  by('filters').innerHTML=filters.map(([k,label,min,max,unit])=>'<div class="filter"><span>'+label+'</span>'+slider(label,min,max,profile()[k],unit,false)+'</div>').join('');
  by('rate').textContent=profile().fps+' FPS';
  all('.filter').forEach((el,i)=>linkSlider(el,v=>{profile()[filters[i][0]]=v;by('rate').textContent=profile().fps+' FPS';}));
}
function drawPanels(){
  const root=by('panels');
  root.classList.toggle('single',cfg.strips.length===1);
  all('#count button').forEach((btn,i)=>selected(btn,i+1===cfg.strips.length));
  root.innerHTML=cfg.strips.map((s,i)=>{
    const channel='Ausgang '+(i+1);
    const opts=screens.map((d,k)=>'<option value="'+(k+1)+'">Monitor '+(k+1)+' · '+d.w+' × '+d.h+'</option>').join('');
    return '<section class="panel" aria-label="'+channel+'">'+
      '<div class="panelHead">'+icon('monitor')+'<h2>'+channel+'</h2><div class="gap"></div><div class="select"><select class="lock" aria-label="Monitor für '+channel+'">'+opts+'</select>'+icon('down')+'</div></div>'+
      '<div class="stage"><div class="display"><canvas class="art" width="640" height="360" aria-label="Schematische Monitorvorschau"></canvas>'+
      '<div class="dots"></div>'+
      corners.map((name,k)=>'<button class="corner lock" aria-label="Startecke '+name+'" title="Start '+name+'" style="left:'+(['-9px','calc(100% + 9px)','calc(100% + 9px)','-9px'][k])+';top:'+(k<2?'-9px':'calc(100% + 9px)')+'"></button>').join('')+
      s.edges.map((v,k)=>'<input class="edge lock '+('trbl'[k])+'" type="number" min="0" max="2048" required value="'+v+'" aria-label="LEDs '+sides[k]+'" title="LEDs '+sides[k]+' · 0 für eine freie Seite">').join('')+
      '</div></div><div class="summary row"></div>'+
      '<div class="controls"><div><span class="label">Laufrichtung</span><div class="direction seg">'+
      '<button class="lock" title="Im Uhrzeigersinn">'+icon('rotate')+'Uhrzeigersinn</button><button class="lock" title="Gegen den Uhrzeigersinn">'+icon('rotate','flip')+'Gegenläufig</button></div></div>'+
      '<div><span class="label" title="Anzahl der LEDs ab der gewählten Ecke bis zum tatsächlichen Start">Versatz</span><div class="stepper"><button class="lock" aria-label="Versatz verringern">−</button><input type="number" aria-label="Versatz" required min="0" max="'+(sum(s)-1)+'" class="lock" value="'+s.shift+'"><button class="lock" aria-label="Versatz erhöhen">+</button></div></div></div>'+
      '<div class="brightness">'+icon('sun')+'Helligkeit'+slider('Helligkeit '+channel,0,100,s.level,'%')+'</div></section>';
  }).join('');
  all('.panel').forEach((panel,i)=>{
    const s=cfg.strips[i],select=panel.querySelector('select');
    if(s.screen>screens.length)select.add(new Option('Monitor fehlt',s.screen));
    select.value=s.screen;
    select.classList.toggle('bad',s.screen>screens.length);
    select.onchange=()=>{
      const twin=cfg.strips.find(q=>q!==s&&q.screen===+select.value);
      if(twin)twin.screen=s.screen;
      s.screen=+select.value;drawPanels();changed();
    };
    landscape(panel.querySelector('canvas'),i);
    const redraw=()=>{refresh();changed();};
    all('.corner',panel).forEach((button,k)=>button.onclick=()=>{s.corner=k+1;s.shift=0;redraw();});
    all('.edge',panel).forEach((el,k)=>el.oninput=()=>{if(el.validity.valid)s.edges[k]=+el.value;redraw();});
    all('.direction button',panel).forEach((el,k)=>el.onclick=()=>{s.clockwise=k===0;redraw();});
    const step=panel.querySelector('.stepper input');
    step.oninput=()=>{if(step.validity.valid)s.shift=+step.value;redraw();};
    all('.stepper button',panel).forEach((el,k)=>el.onclick=()=>{
      const n=sum(s);if(!n)return;
      s.shift=(s.shift+(k?1:-1)+n)%n;step.value=s.shift;redraw();
    });
    linkSlider(panel.querySelector('.brightness'),v=>{s.level=v;refresh();});
  });
  refresh();lock();
}
function refresh(){
  let base=0;
  all('.panel').forEach((panel,i)=>{
    const s=cfg.strips[i], n=sum(s);
    const sel=(q)=>panel.querySelector(q);
    const step=sel('.stepper input');
    step.max=Math.max(0,n-1);
    if(step.validity.valid)s.shift=+step.value;
    all('.edge',panel).forEach((el,k)=>el.classList.toggle('zero',s.edges[k]===0));
    all('.corner',panel).forEach((el,k)=>{el.classList.toggle('active',s.corner===k+1);el.setAttribute('aria-pressed',String(s.corner===k+1));});
    all('.direction button',panel).forEach((el,k)=>selected(el,s.clockwise===(k===0)));
    sel('.summary').innerHTML='<span><b>'+n+' LEDs</b>'+(n?' &nbsp;·&nbsp; Index '+base+'–'+(base+n-1):'')+'</span><span class="gap"></span><span><span class="pin"></span>Start '+corners[s.corner-1]+(s.shift?' + '+s.shift:'')+'</span>';
    sel('.art').style.opacity=0.25+s.level*.0075;
    base+=n;drawLEDs(sel('.dots'),s,i);
  });
}
function drawLEDs(box,s,i){
  const w=box.offsetWidth,h=box.offsetHeight,n=sum(s);
  if(!n||n>2048||!w||!h){box.innerHTML='';return;}
  const pos=[],palette=i?['#ffad82','#ff87a2','#c686fd','#fe83bb']:['#7bfcd7','#5bd8fe','#81a5ff','#59d9ff'];
  let dots='';
  s.edges.forEach((v,k)=>{
    const radius=Math.min(2.15,0.34*((k%2?h:w)-12)/v);
    for(let j=0;j<v;j++){
      const p=(j+.5)/v;
      const x=[6+p*(w-12),w,w-6-p*(w-12),0][k];
      const y=[0,6+p*(h-12),h,h-6-p*(h-12)][k];
      pos.push([x,y,k]);
      dots+='<circle cx="'+x.toFixed(2)+'" cy="'+y.toFixed(2)+'" r="'+radius+'" fill="'+palette[k]+'"/>';
    }
  });
  const dir=s.clockwise?1:-1;
  const start=s.edges.slice(0,s.corner-1).reduce((a,b)=>a+b,0);
  const [x,y,k]=pos[((start+(s.clockwise?0:-1)+dir*s.shift)%n+n)%n];
  const deg=90*k+(dir===1?0:180);
  const marker='<g transform="translate('+x+' '+y+') rotate('+deg+')"><path d="M -3 -5 L 6 0 L -3 5 Z" fill="#68ffd3" stroke="#09261d" stroke-width="1"/></g>';
  box.innerHTML='<svg viewBox="0 0 '+w+' '+h+'" aria-hidden="true"><g opacity="'+(.25+s.level*.0075)+'" style="filter:drop-shadow(0 0 3px '+palette[0]+'88)">'+dots+'</g>'+marker+'</svg>';
}
window.addEventListener('resize',()=>{if(cfg)refresh();});
document.addEventListener('focusin',e=>{if(e.target.type==='number')e.target.select();});
document.addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='s'){e.preventDefault();changed();}});
// Two small deterministic illustrations. Screenshots never enter the web view.
function landscape(canvas,warm){
  const c=canvas.getContext('2d'),w=640,h=360;
  let seed=warm?883:302;
  const rnd=()=>((seed=seed*16807%2147483647)/2147483647);
  const grad=(y,end,colors)=>{
    const g=c.createLinearGradient(0,y,0,end);
    colors.forEach((v,i)=>g.addColorStop(i/(colors.length-1),v));return g;
  };
  const circle=(x,y,r,fill)=>{c.fillStyle=fill;c.beginPath();c.arc(x,y,r,0,Math.PI*2);c.fill();};
  c.fillStyle=grad(0,240,warm?['#513588','#af5194','#ff896d','#ffcd85']:['#12224c','#18578b','#219dba','#a5f8dd']);
  c.fillRect(0,0,w,h);
  for(let i=0;i<180;i++)circle(rnd()*w,rnd()*144,rnd()*1.25,'rgba(255,255,255,'+rnd()*.85+')');
  if(!warm){
    for(let i=-20;i<w+40;i++){
      const a=i/91,y=115+25*Math.sin(a)-i*.1+18*Math.sin(a*.5);
      c.fillStyle=grad(y-118,y+15,['#1eeba900','#42ffc533','#60ffca88','#54ffdc00']);
      c.globalAlpha=.35+rnd()*.41;
      c.fillRect(i,y-118,1.7,133);
    }
    c.globalAlpha=1;
  }
  const sunX=warm?394:222,sunY=warm?151:86;
  const glow=c.createRadialGradient(sunX,sunY,10,sunX,sunY,165);
  glow.addColorStop(0,warm?'#ffde8aee':'#84eff699');glow.addColorStop(1,'#ffffff00');
  circle(sunX,sunY,165,glow);circle(sunX,sunY,warm?43:18,warm?'#fff5b4':'#e0fffc');
  const colors=warm?['#cd6271','#94476b','#653463','#352449','#161831']:['#3798ae','#236b94','#1b4973','#102d54','#081d36'];
  const horizon=246;
  function ridge(points,layer,trees){
    const heights=[];
    c.fillStyle=colors[layer];c.beginPath();c.moveTo(0,h);
    for(let x=0;x<=w;x++){
      const t=x/w*(points.length-1),j=Math.floor(t),f=t-j;
      const y=points[j]*(1-f)+(points[j+1]||0)*f+3*Math.sin(x/8)+2*Math.sin(x/4)+rnd()*4;
      heights.push(y);c.lineTo(x,y);
    }
    c.lineTo(w,h);c.fill();
    if(trees)for(let x=0;x<w;x+=1+rnd()*3){
      const y=heights[Math.floor(x)]+3;
      const size=(.2+rnd())*trees*(.17+Math.pow(Math.abs(x-340)/340,2));
      for(let j=0;j<3;j++){
        c.beginPath();c.moveTo(x,y-size*(1-j*.21));
        c.lineTo(x-size*(.09+j*.03),y-size*(.55-j*.3));
        c.lineTo(x+size*(.09+j*.03),y-size*(.55-j*.3));c.fill();
      }
    }
  }
  ridge(warm?[106,144,138,169,159,192,166,183,146,120,128]:[137,104,151,134,173,149,173,129,87,135,105],0);
  ridge(warm?[135,114,169,145,182,193,211,183,195,162,154]:[121,165,144,179,187,172,184,158,179,144,137],1);
  ridge([162,148,174,199,196,215,201,192,162,148,158],2,10);
  ridge([166,187,203,220,232,241,222,210,207,181,173],3,34);
  c.fillStyle=grad(horizon,h,warm?['#eb807f','#8f5081','#362b56']:['#62cacf','#26699a','#112f53']);
  c.fillRect(0,horizon,w,h-horizon);
  for(let i=0;i<1100;i++){
    const y=horizon+rnd()*120,x=rnd()*w;
    c.fillStyle=Math.abs(x-sunX)<rnd()*(y-horizon+45)?(warm?'#ffda9080':'#bafff877'):'#151d412b';
    c.fillRect(x,y,1+rnd()*31,1+rnd());
  }
  ridge([201,237,254,265,321,403,360,301,254,232,218],4,92);
}
send('init');
