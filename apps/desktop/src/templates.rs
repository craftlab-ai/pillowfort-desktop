use pf_core::{GameDimension, GameFile, TemplateMeta};

pub fn list_templates() -> Vec<TemplateMeta> {
    vec![
        TemplateMeta {
            id: "neon-bounce-2d".into(),
            name: "Neon Bounce".into(),
            description: "Platformer arcade 2D com física elástica, coleta de estrelas e sintetizador WebAudio.".into(),
            dimension: GameDimension::TwoD,
            accent_color: "#22d3ee".into(),
            tags: vec!["2D".into(), "Arcade".into(), "Física".into()],
        },
        TemplateMeta {
            id: "prism-tunnel-3d".into(),
            name: "Prism Tunnel 3D".into(),
            description: "Corredor 3D em perspectiva projetiva com obstáculos neon, velocidade progressiva e efeito synthwave.".into(),
            dimension: GameDimension::ThreeD,
            accent_color: "#f43f5e".into(),
            tags: vec!["3D".into(), "Runner".into(), "Synthwave".into()],
        },
    ]
}

pub fn template_files(template_id: &str) -> Option<(TemplateMeta, Vec<GameFile>)> {
    let meta = list_templates().into_iter().find(|t| t.id == template_id)?;
    let files = match template_id {
        "neon-bounce-2d" => vec![GameFile {
            path: "index.html".into(),
            content: NEON_BOUNCE_HTML.into(),
        }],
        "prism-tunnel-3d" => vec![GameFile {
            path: "index.html".into(),
            content: PRISM_TUNNEL_3D_HTML.into(),
        }],
        _ => return None,
    };
    Some((meta, files))
}

const NEON_BOUNCE_HTML: &str = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
  <meta charset="UTF-8" />
  <title>Neon Bounce</title>
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    html, body { width: 100%; height: 100%; overflow: hidden; background: #090d1a; font-family: system-ui, sans-serif; }
    canvas { display: block; width: 100vw; height: 100vh; }
  </style>
</head>
<body>
<canvas id="game"></canvas>
<script>
const canvas = document.getElementById('game');
const ctx = canvas.getContext('2d');
let W = canvas.width = window.innerWidth;
let H = canvas.height = window.innerHeight;
window.addEventListener('resize', () => { W = canvas.width = window.innerWidth; H = canvas.height = window.innerHeight; });

let audioCtx = null;
function beep(freq, dur = 0.08, type = 'triangle') {
  try {
    if (!audioCtx) audioCtx = new (window.AudioContext || window.webkitAudioContext)();
    const osc = audioCtx.createOscillator();
    const gain = audioCtx.createGain();
    osc.type = type;
    osc.frequency.value = freq;
    gain.gain.setValueAtTime(0.12, audioCtx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + dur);
    osc.connect(gain); gain.connect(audioCtx.destination);
    osc.start(); osc.stop(audioCtx.currentTime + dur);
  } catch (_) {}
}

const keys = {};
window.addEventListener('keydown', (e) => { keys[e.code] = true; if (e.code === 'KeyR' && state.over) reset(); });
window.addEventListener('keyup', (e) => { keys[e.code] = false; });

let state = {};
function reset() {
  state = {
    score: 0,
    over: false,
    player: { x: W * 0.2, y: H * 0.4, vx: 0, vy: 0, r: 18 },
    platforms: [
      { x: 0, y: H - 48, w: W, h: 48, color: '#1e293b' },
      { x: W * 0.12, y: H * 0.72, w: 190, h: 16, color: '#22d3ee' },
      { x: W * 0.44, y: H * 0.56, w: 210, h: 16, color: '#a855f7' },
      { x: W * 0.72, y: H * 0.40, w: 180, h: 16, color: '#f43f5e' },
    ],
    stars: [],
    particles: [],
  };
  spawnStar();
}

function spawnStar() {
  state.stars.push({
    x: 80 + Math.random() * (W - 160),
    y: 90 + Math.random() * (H - 220),
    r: 12,
    phase: Math.random() * Math.PI * 2
  });
}

function burst(x, y, color) {
  for (let i = 0; i < 16; i++) {
    const a = (Math.PI * 2 * i) / 16;
    const sp = 2 + Math.random() * 4;
    state.particles.push({ x, y, vx: Math.cos(a) * sp, vy: Math.sin(a) * sp, life: 1, color });
  }
}

reset();

function loop() {
  requestAnimationFrame(loop);
  ctx.fillStyle = '#090d1a';
  ctx.fillRect(0, 0, W, H);

  // Grid sutil de fundo
  ctx.strokeStyle = 'rgba(56,189,248,0.06)';
  ctx.lineWidth = 1;
  for (let x = 0; x < W; x += 48) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke(); }
  for (let y = 0; y < H; y += 48) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke(); }

  const p = state.player;
  if (keys['ArrowLeft'] || keys['KeyA']) p.vx -= 0.75;
  if (keys['ArrowRight'] || keys['KeyD']) p.vx += 0.75;
  p.vx *= 0.88;
  p.vy += 0.58;
  p.x += p.vx;
  p.y += p.vy;

  if (p.x < p.r) { p.x = p.r; p.vx *= -0.6; }
  if (p.x > W - p.r) { p.x = W - p.r; p.vx *= -0.6; }

  let grounded = false;
  for (const pl of state.platforms) {
    if (p.vy >= 0 && p.x + p.r > pl.x && p.x - p.r < pl.x + pl.w && p.y + p.r >= pl.y && p.y + p.r <= pl.y + pl.h + p.vy + 4) {
      p.y = pl.y - p.r;
      p.vy = 0;
      grounded = true;
    }
    ctx.fillStyle = pl.color;
    ctx.shadowColor = pl.color;
    ctx.shadowBlur = 12;
    ctx.fillRect(pl.x, pl.y, pl.w, pl.h);
    ctx.shadowBlur = 0;
  }

  if (grounded && (keys['Space'] || keys['ArrowUp'] || keys['KeyW'])) {
    p.vy = -14.5;
    beep(340, 0.09);
  }

  // Estrelas
  for (let i = state.stars.length - 1; i >= 0; i--) {
    const s = state.stars[i];
    s.phase += 0.08;
    const pulse = 1 + Math.sin(s.phase) * 0.16;
    ctx.save();
    ctx.translate(s.x, s.y);
    ctx.scale(pulse, pulse);
    ctx.fillStyle = '#facc15';
    ctx.shadowColor = '#facc15';
    ctx.shadowBlur = 18;
    ctx.beginPath();
    ctx.arc(0, 0, s.r, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    const dx = p.x - s.x, dy = p.y - s.y;
    if (Math.hypot(dx, dy) < p.r + s.r) {
      state.stars.splice(i, 1);
      state.score += 10;
      beep(660, 0.12, 'sine');
      burst(s.x, s.y, '#facc15');
      spawnStar();
    }
  }

  // Partículas
  for (let i = state.particles.length - 1; i >= 0; i--) {
    const pt = state.particles[i];
    pt.x += pt.vx; pt.y += pt.vy; pt.life -= 0.03;
    if (pt.life <= 0) { state.particles.splice(i, 1); continue; }
    ctx.globalAlpha = pt.life;
    ctx.fillStyle = pt.color;
    ctx.fillRect(pt.x - 3, pt.y - 3, 6, 6);
    ctx.globalAlpha = 1;
  }

  // Player
  ctx.fillStyle = '#38bdf8';
  ctx.shadowColor = '#38bdf8';
  ctx.shadowBlur = 20;
  ctx.beginPath();
  ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
  ctx.fill();
  ctx.shadowBlur = 0;

  // HUD
  ctx.fillStyle = '#f8fafc';
  ctx.font = 'bold 20px system-ui';
  ctx.fillText('NEON BOUNCE   SCORE: ' + state.score, 22, 36);
  ctx.fillStyle = '#94a3b8';
  ctx.font = '13px system-ui';
  ctx.fillText('Mover: A/D ou Setas  •  Pular: Espaço / W', 22, 58);
}
loop();
</script>
</body>
</html>
"#;

const PRISM_TUNNEL_3D_HTML: &str = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
  <meta charset="UTF-8" />
  <title>Prism Tunnel 3D</title>
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    html, body { width: 100%; height: 100%; overflow: hidden; background: #070510; font-family: system-ui, sans-serif; }
    canvas { display: block; width: 100vw; height: 100vh; }
  </style>
</head>
<body>
<canvas id="game"></canvas>
<script>
const canvas = document.getElementById('game');
const ctx = canvas.getContext('2d');
let W = canvas.width = window.innerWidth;
let H = canvas.height = window.innerHeight;
window.addEventListener('resize', () => { W = canvas.width = window.innerWidth; H = canvas.height = window.innerHeight; });

const keys = {};
window.addEventListener('keydown', (e) => { keys[e.code] = true; if (e.code === 'KeyR') reset(); });
window.addEventListener('keyup', (e) => { keys[e.code] = false; });

let playerX = 0, speed = 0.22, score = 0, gameOver = false, t = 0;
let obstacles = [];

function reset() {
  playerX = 0; speed = 0.22; score = 0; gameOver = false; obstacles = [];
  for (let i = 0; i < 14; i++) {
    obstacles.push({ x: (Math.random() - 0.5) * 4.2, z: 12 + i * 5.5, color: i % 2 ? '#f43f5e' : '#a855f7' });
  }
}
reset();

function project(x, y, z) {
  const fov = Math.min(W, H) * 0.72;
  const scale = fov / Math.max(0.2, z);
  return { sx: W / 2 + x * scale, sy: H / 2 + y * scale, scale };
}

function loop() {
  requestAnimationFrame(loop);
  t += 0.016;
  ctx.fillStyle = '#070510';
  ctx.fillRect(0, 0, W, H);

  if (!gameOver) {
    if (keys['ArrowLeft'] || keys['KeyA']) playerX -= 0.09;
    if (keys['ArrowRight'] || keys['KeyD']) playerX += 0.09;
    playerX = Math.max(-2.2, Math.min(2.2, playerX));
    speed = Math.min(0.55, speed + 0.00008);
    score += speed * 2;
  }

  // Anéis 3D do túnel
  for (let i = 1; i <= 22; i++) {
    const z = ((i * 3.5 - (t * speed * 45) % 3.5) + 0.5);
    const tl = project(-3, -1.8, z);
    const br = project(3, 1.8, z);
    ctx.strokeStyle = `rgba(34, 211, 238, ${Math.max(0.05, 0.55 - z / 85)})`;
    ctx.lineWidth = Math.max(1, 3 - z / 30);
    ctx.strokeRect(tl.sx, tl.sy, br.sx - tl.sx, br.sy - tl.sy);
  }

  // Obstáculos 3D ordenados do mais distante para o mais próximo
  obstacles.sort((a, b) => b.z - a.z);
  for (const ob of obstacles) {
    if (!gameOver) {
      ob.z -= speed * 1.4;
      if (ob.z < 0.8) {
        if (Math.abs(ob.x - playerX) < 0.72) gameOver = true;
        ob.z = 75;
        ob.x = (Math.random() - 0.5) * 4.2;
      }
    }
    const p = project(ob.x - playerX * 0.25, 0.9, ob.z);
    const sz = p.scale * 0.75;
    ctx.fillStyle = ob.color;
    ctx.shadowColor = ob.color;
    ctx.shadowBlur = 16;
    ctx.fillRect(p.sx - sz / 2, p.sy - sz, sz, sz * 1.2);
    ctx.shadowBlur = 0;
  }

  // Nave do jogador
  const ship = project(playerX * 0.75, 1.15, 2.4);
  ctx.fillStyle = '#38bdf8';
  ctx.shadowColor = '#38bdf8';
  ctx.shadowBlur = 22;
  ctx.beginPath();
  ctx.moveTo(ship.sx, ship.sy - 26);
  ctx.lineTo(ship.sx - 28, ship.sy + 18);
  ctx.lineTo(ship.sx + 28, ship.sy + 18);
  ctx.closePath();
  ctx.fill();
  ctx.shadowBlur = 0;

  ctx.fillStyle = '#f8fafc';
  ctx.font = 'bold 20px system-ui';
  ctx.fillText('PRISM TUNNEL 3D   DIST: ' + Math.floor(score) + 'm', 22, 36);
  ctx.fillStyle = '#94a3b8';
  ctx.font = '13px system-ui';
  ctx.fillText('Desviar: A/D ou Setas  •  Reiniciar: R', 22, 58);

  if (gameOver) {
    ctx.fillStyle = 'rgba(7,5,16,0.72)';
    ctx.fillRect(0, 0, W, H);
    ctx.fillStyle = '#f43f5e';
    ctx.font = 'bold 42px system-ui';
    ctx.textAlign = 'center';
    ctx.fillText('COLISÃO!', W / 2, H / 2 - 12);
    ctx.fillStyle = '#e2e8f0';
    ctx.font = '18px system-ui';
    ctx.fillText('Pressione R para jogar novamente', W / 2, H / 2 + 26);
    ctx.textAlign = 'left';
  }
}
loop();
</script>
</body>
</html>
"#;
