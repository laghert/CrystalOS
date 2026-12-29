/* ================= szachy (pełne zasady) =================
   Stan: tablica 64 pól, strona na ruchu, prawa do roszady, pole bicia w przelocie.
   W instalatorze przeciwnikiem będzie Stockfish (silnik z Lichess); tu gra prosty bot. */
const START='rnbqkbnrpppppppp................................PPPPPPPPRNBQKBNR';
const white=p=>p!=='.'&&p===p.toUpperCase();
const onB=(r,c)=>r>=0&&r<8&&c>=0&&c<8;
const KN=[[1,2],[2,1],[-1,2],[-2,1],[1,-2],[2,-1],[-1,-2],[-2,-1]];
const DIAG=[[1,1],[1,-1],[-1,1],[-1,-1]],ORTH=[[1,0],[-1,0],[0,1],[0,-1]],ALL=DIAG.concat(ORTH);
function attacked(b,sq,byW){
  const r=sq>>3,c=sq&7,is=(y,x,k)=>onB(y,x)&&b[y*8+x]===(byW?k.toUpperCase():k);
  const pr=byW?1:-1;
  if(is(r+pr,c-1,'p')||is(r+pr,c+1,'p'))return true;
  if(KN.some(([y,x])=>is(r+y,c+x,'n'))||ALL.some(([y,x])=>is(r+y,c+x,'k')))return true;
  for(const[dirs,k]of[[DIAG,'b'],[ORTH,'r']])for(const[y,x]of dirs)for(let n=1;n<8;n++){
    const rr=r+y*n,cc=c+x*n;if(!onB(rr,cc))break;const q=b[rr*8+cc];if(q==='.')continue;
    if(white(q)===byW&&(q.toLowerCase()===k||q.toLowerCase()==='q'))return true;break}
  return false;
}
function pseudo(g){
  const{b,w,cast,ep}=g,out=[];
  for(let i=0;i<64;i++){const p=b[i];if(p==='.'||white(p)!==w)continue;const r=i>>3,c=i&7,k=p.toLowerCase();
    const add=(y,x)=>{if(!onB(y,x))return false;const q=b[y*8+x];if(q!=='.'&&white(q)===w)return false;out.push([i,y*8+x]);return q==='.'};
    if(k==='p'){const d=w?-1:1,last=w?0:7;const push=t=>{if((t>>3)===last)for(const pr of'qrbn')out.push([i,t,pr]);else out.push([i,t])};
      if(onB(r+d,c)&&b[(r+d)*8+c]==='.'){push((r+d)*8+c);if(r===(w?6:1)&&b[(r+2*d)*8+c]==='.')out.push([i,(r+2*d)*8+c])}
      for(const x of[c-1,c+1])if(onB(r+d,x)){const t=(r+d)*8+x,q=b[t];if((q!=='.'&&white(q)!==w)||t===ep)push(t)}}
    else if(k==='n')KN.forEach(([y,x])=>add(r+y,c+x));
    else if(k==='k'){ALL.forEach(([y,x])=>add(r+y,c+x));const home=w?60:4;
      if(i===home&&!attacked(b,i,!w)){
        if(cast.includes(w?'K':'k')&&b[i+1]==='.'&&b[i+2]==='.'&&!attacked(b,i+1,!w))out.push([i,i+2]);
        if(cast.includes(w?'Q':'q')&&b[i-1]==='.'&&b[i-2]==='.'&&b[i-3]==='.'&&!attacked(b,i-1,!w))out.push([i,i-2])}}
    else{const dirs=k==='b'?DIAG:k==='r'?ORTH:ALL;for(const[y,x]of dirs)for(let n=1;n<8;n++)if(!add(r+y*n,c+x*n))break}}
  return out;
}
function play(g,[f,t,pr]){
  const b=g.b.slice(),p=b[f],k=p.toLowerCase();let{cast}=g,ep=-1;
  b[t]=pr?(g.w?pr.toUpperCase():pr):p;b[f]='.';
  if(k==='p'){if(t===g.ep)b[t+(g.w?8:-8)]='.';if(Math.abs(t-f)===16)ep=(f+t)/2}
  if(k==='k'){cast=cast.replace(g.w?/[KQ]/g:/[kq]/g,'');if(t-f===2){b[f+1]=b[f+3];b[f+3]='.'}if(f-t===2){b[f-1]=b[f-4];b[f-4]='.'}}
  for(const[sq,flag]of[[63,'K'],[56,'Q'],[7,'k'],[0,'q']])if(f===sq||t===sq)cast=cast.replace(flag,'');
  return{b,w:!g.w,cast,ep};
}
const inCheck=(g,w)=>attacked(g.b,g.b.indexOf(w?'K':'k'),!w);
const legal=g=>pseudo(g).filter(m=>!inCheck(play(g,m),g.w));
const VAL={p:100,n:320,b:330,r:500,q:900,k:0};
function evalFor(g){let s=0;for(let i=0;i<64;i++){const p=g.b[i];if(p==='.')continue;const k=p.toLowerCase(),r=i>>3,c=i&7;
  let v=VAL[k]+(k==='k'?0:(3.5-Math.max(Math.abs(r-3.5),Math.abs(c-3.5)))*(k==='p'?8:12));if(k==='p')v+=(white(p)?6-r:r-1)*6;s+=white(p)?v:-v}
  return g.w?s:-s}
function search(g,d,a,beta){
  if(!d)return evalFor(g);const ms=legal(g);if(!ms.length)return inCheck(g,g.w)?-99999-d:0;
  ms.sort((x,y)=>(g.b[y[1]]!=='.')-(g.b[x[1]]!=='.'));
  for(const m of ms){const v=-search(play(g,m),d-1,-beta,-a);if(v>=beta)return v;if(v>a)a=v}return a;
}
/* Figury: własne, proste sylwetki w kryształowym stylu. */
const SHAPES={
 p:'<circle cx="20" cy="12" r="6"/><path d="M14 31l3-12h6l3 12z"/>',
 r:'<path d="M11 8h5v4h2.500V8h3v4H24V8h5v9l-3 2 1 12H13l1-12-3-2z"/>',
 n:'<path d="M13 31c0-9 7-9 6-14l-7 4-3-5 9-9 1-4 4 4c7 3 9 12 6 24z"/>',
 b:'<path d="M20 4l7 10-3 8 3 9H13l3-9-3-8z"/><path d="M20 9v9M17 13h6" fill="none"/>',
 q:'<path d="M8 12l7 6 5-13 5 13 7-6-4 19H12z"/>',
 k:'<path d="M18 4h4v4h4v4h-4v4h-4v-4h-4V8h4zM12 31l-3-14 7 3 4-3 4 3 7-3-3 14z"/>'};
const piece=p=>{const w=white(p);return`<svg viewBox="0 0 40 40" fill="${w?'#fff':'#3a2378'}" stroke="${w?'#3a2378':'#e9ddff'}" stroke-width="1.8" stroke-linejoin="round">${SHAPES[p.toLowerCase()]}<path d="M10 34h20v3H10z"/></svg>`};
function chessGame(box){
  let g={b:[...START],w:true,cast:'KQkq',ep:-1},sel=-1,busy=false,last=[],level=2,over=false;
  act('chess','Ty grasz białymi.');
  const finish=()=>{if(legal(g).length)return false;over=true;const mate=inCheck(g,g.w);act(mate&&!g.w?'party':mate?'party':'think',mate?(g.w?'Mat! Tym razem ja.':'Mat! Wygrywasz!'):'Pat. Remis.');return true};
  const paint=()=>{const ms=sel<0?[]:legal(g).filter(m=>m[0]===sel);
    box.innerHTML=`<div class="gamebar"><span>Poziom:</span>${['Łatwy','Średni','Trudny'].map((n,i)=>`<button class="btn lv ${level===i+1?'p':''}" data-l="${i+1}">${n}</button>`).join('')}<button class="btn" id="newg">Od nowa</button></div><div class="chess">${g.b.map((p,i)=>`<b class="${((i>>3)+i)%2?'d':''} ${i===sel?'sel':''} ${last.includes(i)?'last':''} ${ms.some(m=>m[1]===i)?'to':''}">${p==='.'?'':piece(p)}</b>`).join('')}</div>`;
    box.querySelectorAll('.lv').forEach(e=>e.onclick=()=>{level=+e.dataset.l;paint()});
    box.querySelector('#newg').onclick=()=>chessGame(box);
    box.querySelectorAll('.chess b').forEach((e,i)=>e.onclick=()=>{if(busy||over)return;const m=ms.find(m=>m[1]===i);
      if(m){g=play(g,m);last=[m[0],m[1]];sel=-1;paint();if(finish())return;busy=true;say('Hmm…');anim='think';animStart=performance.now();later(bot,450)}
      else{sel=g.b[i]!=='.'&&white(g.b[i])===g.w?i:-1;paint()}})};
  const bot=()=>{let ms=legal(g),best=ms[0],bv=-1e9;const noise=level===1?220:level===2?25:4;
    for(const m of ms){const v=-search(play(g,m),level,-1e9,1e9)+Math.random()*noise;if(v>bv){bv=v;best=m}}
    const took=g.b[best[1]]!=='.';g=play(g,best);last=[best[0],best[1]];busy=false;paint();
    if(!finish())act('chess',inCheck(g,g.w)?'Szach!':took?'Mniam, moje!':'Twój ruch.')};
  paint();stopGame=()=>{over=true};
}
/* ================= łap kryształy ================= */
function catchGame(box){
  act('party','Łap ze mną kryształy! Unikaj śmieci.',()=>act('idle',''));
  box.innerHTML='<canvas id="catch" width="500" height="300"></canvas>';
  const cv=box.firstChild,c=cv.getContext('2d'),face=new Image();face.src=IMG.face;
  let x=250,tx=250,score=0,lives=3,items=[],t=0,run=true,best=+(window.bestScore||0),raf;
  const move=e=>{const r=cv.getBoundingClientRect();tx=(e.clientX-r.left)*cv.width/r.width};
  cv.onmousemove=move;cv.onclick=()=>{if(!lives){score=0;lives=3;items=[];loop()}};
  const key=e=>{if(e.key==='ArrowLeft')tx-=45;if(e.key==='ArrowRight')tx+=45};addEventListener('keydown',key);
  const gem=(q)=>{c.save();c.translate(q.x,q.y);c.rotate(q.a);if(q.bad){c.fillStyle='#8a8f9c';c.fillRect(-9,-12,18,24);c.fillStyle='#c6c9d2';c.fillRect(-11,-15,22,4)}
    else{const g=c.createLinearGradient(-10,-14,10,14);g.addColorStop(0,'#ffbfe2');g.addColorStop(.5,q.col);g.addColorStop(1,'#4e319c');c.fillStyle=g;c.beginPath();c.moveTo(0,-15);c.lineTo(11,-4);c.lineTo(0,15);c.lineTo(-11,-4);c.closePath();c.fill()}c.restore()};
  function loop(){if(!run)return;t++;tx=Math.max(35,Math.min(465,tx));x+=(tx-x)*.22;
    if(t%Math.max(16,42-score)===0)items.push({x:25+Math.random()*450,y:-20,v:2+Math.random()*1.5+score*.05,a:0,bad:Math.random()<.22,col:['#f257cf','#8e3fc4','#4cc9f0','#ffd35c'][Math.random()*4|0]});
    c.clearRect(0,0,500,300);for(let i=0;i<18;i++){c.fillStyle='#ffffff22';c.beginPath();c.arc((i*97)%500,300-((t*(1+i%3)*.5+i*53)%320),2+i%4,0,7);c.fill()}
    items=items.filter(q=>{q.y+=q.v;q.a+=.04;gem(q);if(q.y>232&&q.y<285&&Math.abs(q.x-x)<38){q.bad?lives--:score++;return false}return q.y<320});
    c.save();c.translate(x,258+Math.sin(t/9)*3);c.rotate((tx-x)*.004);if(face.complete)c.drawImage(face,-48,-48,96,96);c.restore();
    c.fillStyle='#fff';c.font='600 16px sans-serif';c.fillText(`Kryształy: ${score}   Rekord: ${Math.max(best,score)}   ${'♥'.repeat(lives)}`,12,22);
    if(!lives){window.bestScore=best=Math.max(best,score);c.textAlign='center';c.font='800 30px sans-serif';c.fillText('Koniec! Kliknij, żeby zagrać jeszcze raz.'.slice(0,8),250,135);c.font='16px sans-serif';c.fillText('Kliknij, żeby zagrać jeszcze raz',250,165);c.textAlign='left';return}
    raf=requestAnimationFrame(loop)}
  loop();stopGame=()=>{run=false;cancelAnimationFrame(raf);removeEventListener('keydown',key)};
}
/* ================= saper ================= */
function minesGame(box){
  act('think','Uważaj, gdzie klikasz.');
  const N=9,m=new Set();while(m.size<10)m.add(Math.random()*81|0);const open=new Set(),flag=new Set();let over=false;
  const around=i=>{const r=i/N|0,c=i%N,a=[];for(let y=-1;y<2;y++)for(let x=-1;x<2;x++)if((x||y)&&r+y>=0&&r+y<N&&c+x>=0&&c+x<N)a.push((r+y)*N+c+x);return a};
  const reveal=i=>{if(open.has(i)||flag.has(i))return;open.add(i);if(!m.has(i)&&!around(i).some(j=>m.has(j)))around(i).forEach(reveal)};
  const draw=()=>{box.innerHTML='<div class="mines">'+[...Array(81)].map((_,i)=>{const n=around(i).filter(j=>m.has(j)).length,o=open.has(i);return`<b class="${o?'o':''}">${o?(m.has(i)?'✹':n||''):flag.has(i)?'⚑':''}</b>`}).join('')+'</div>';
    box.querySelectorAll('b').forEach((e,i)=>{e.oncontextmenu=ev=>{ev.preventDefault();if(open.has(i))return;flag.has(i)?flag.delete(i):flag.add(i);draw()};
      e.onclick=()=>{if(over||flag.has(i))return;reveal(i);if(m.has(i)){over=true;m.forEach(j=>open.add(j));act('error','Bum! Jeszcze raz?')}else if(open.size===71){over=true;act('party','Wszystkie miny ominięte!')}draw()}})};
  draw();stopGame=()=>{};
}
