/* Procedural anime-inspired demo art + interactive tilt/scaling for the Lakomics Card Redesign mockup. */
(function () {
  const TIERS = [
    { key: "n", label: "N", desc: "매트 인쇄", stars: 1, serial: null },
    { key: "r", label: "R", desc: "실버 헤어라인 · 광택", stars: 2, serial: null },
    { key: "sr", label: "SR", desc: "프리즘 포일", stars: 3, serial: null },
    { key: "ssr", label: "SSR", desc: "풀아트 · 입체 누끼", stars: 4, serial: null },
    { key: "ur", label: "UR", desc: "골드 포일 · 시리얼", stars: 5, serial: "#014" },
    { key: "lr", label: "LR", desc: "별빛 한정 · 입체 돌출", stars: 6, serial: "#003" },
  ];

  const SAMPLES = {
    crimson: {
      name: "아스카 랑그레이",
      series: "신세기 에반게리온",
      tint: "#b83c4c",
      bgStops: ["#2e1019", "#692030", "#c95a46", "#f2c18d"],
      hair: "#c84a32",
      hairHi: "#f39268",
      coat: "#221824",
      accent: "#e5484d",
      skin: "#fae2d2",
      eye: "#4fa8e8",
      aspect: [720, 1000],
      headroom: true,
    },
    indigo: {
      name: "쿠사나기 모토코",
      series: "공각기동대 SAC",
      tint: "#3e5ca8",
      bgStops: ["#0c1328", "#1c2d5c", "#355c9e", "#87b5e8"],
      hair: "#2d2a5e",
      hairHi: "#6d74c7",
      coat: "#161a26",
      accent: "#60c5e8",
      skin: "#f3e2da",
      eye: "#d44b5e",
      aspect: [720, 1000],
      headroom: true,
    },
    amber: {
      name: "바이올렛 에버가든",
      series: "바이올렛 에버가든",
      tint: "#a67c32",
      bgStops: ["#1d1912", "#473b24", "#9c7c42", "#f5e3b0"],
      hair: "#dfb865",
      hairHi: "#fff0b8",
      coat: "#20334f",
      accent: "#48a88d",
      skin: "#fce8da",
      eye: "#3c85bf",
      aspect: [960, 960], // Square image stress-test
      headroom: true,
    },
  };

  function mixHex(a, b, t) {
    const pa = parseInt(a.slice(1), 16), pb = parseInt(b.slice(1), 16);
    const ch = [16, 8, 0].map(s => {
      const va = (pa >> s) & 255, vb = (pb >> s) & 255;
      return Math.round(va + (vb - va) * t);
    });
    return "#" + ch.map(v => v.toString(16).padStart(2, "0")).join("");
  }

  /* Draws a stylized illustration portrait (full scene or transparent cutout) */
  function makeArt(sample, mode) {
    const [W, H] = sample.aspect;
    const cv = document.createElement("canvas");
    cv.width = W; cv.height = H;
    const c = cv.getContext("2d");

    if (mode === "full" || mode === "brokenBg") {
      // Rich atmospheric background
      const g = c.createLinearGradient(0, 0, W * 0.4, H);
      g.addColorStop(0, sample.bgStops[0]);
      g.addColorStop(0.45, sample.bgStops[1]);
      g.addColorStop(0.82, sample.bgStops[2]);
      g.addColorStop(1, sample.bgStops[3]);
      c.fillStyle = g;
      c.fillRect(0, 0, W, H);

      // Bokeh & architectural light shafts
      for (let i = 0; i < 6; i++) {
        const bx = W * (0.15 + i * 0.16), by = H * (0.18 + (i % 3) * 0.24), br = W * (0.18 + (i % 2) * 0.12);
        const rg = c.createRadialGradient(bx, by, 0, bx, by, br);
        rg.addColorStop(0, "rgba(255,244,225,0.22)");
        rg.addColorStop(1, "transparent");
        c.fillStyle = rg;
        c.fillRect(bx - br, by - br, br * 2, br * 2);
      }
      c.strokeStyle = "rgba(255,255,255,0.12)";
      c.lineWidth = 2;
      for (let i = 0; i < 5; i++) {
        c.beginPath();
        c.moveTo(-40 + i * 190, 0);
        c.lineTo(140 + i * 190, H);
        c.stroke();
      }
      // Simulated stray text fragment at top-left if brokenBg
      if (mode === "brokenBg") {
        c.fillStyle = "rgba(255,255,255,0.85)";
        c.font = "700 42px sans-serif";
        c.fillText("CHAPTER 04", 36, 68);
      }
    }

    // Character silhouette centered cleanly
    const cx = W * 0.5;
    const headY = mode === "clippedTop" ? H * 0.08 : H * 0.30;
    const scale = Math.min(W, H) / 720;

    c.save();
    c.translate(cx, headY);
    c.scale(scale, scale);

    // Back hair billowing
    c.fillStyle = sample.hair;
    c.beginPath();
    c.moveTo(-125, -20);
    c.bezierCurveTo(-185, 110, -210, 320, -170, 520);
    c.lineTo(175, 520);
    c.bezierCurveTo(215, 310, 190, 100, 125, -20);
    c.bezierCurveTo(100, -145, -100, -145, -125, -20);
    c.closePath();
    c.fill();

    // Shoulders & coat
    c.fillStyle = sample.coat;
    c.beginPath();
    c.moveTo(-52, 162);
    c.bezierCurveTo(-155, 190, -225, 290, -250, 620);
    c.lineTo(250, 620);
    c.bezierCurveTo(225, 290, 155, 190, 52, 162);
    c.closePath();
    c.fill();

    // Coat lapel highlight + ribbon accent
    c.fillStyle = sample.accent;
    c.beginPath();
    c.moveTo(0, 215);
    c.lineTo(-42, 305);
    c.lineTo(0, 280);
    c.lineTo(42, 305);
    c.closePath();
    c.fill();
    c.strokeStyle = "rgba(255,255,255,0.22)";
    c.lineWidth = 4;
    c.beginPath();
    c.moveTo(-54, 174); c.lineTo(-92, 325);
    c.moveTo(54, 174); c.lineTo(92, 325);
    c.stroke();

    // Neck & face
    c.fillStyle = mixHex(sample.skin, "#c99a8a", 0.18);
    c.fillRect(-26, 118, 52, 62);
    c.fillStyle = sample.skin;
    c.beginPath();
    c.moveTo(-84, 8);
    c.bezierCurveTo(-84, 88, -46, 134, 0, 140);
    c.bezierCurveTo(46, 134, 84, 88, 84, 8);
    c.bezierCurveTo(84, -76, -84, -76, -84, 8);
    c.closePath();
    c.fill();

    // Eyes
    [-36, 36].forEach(ex => {
      c.fillStyle = "#181620";
      c.beginPath(); c.ellipse(ex, 42, 18, 13, 0, 0, Math.PI * 2); c.fill();
      c.fillStyle = sample.eye;
      c.beginPath(); c.ellipse(ex, 44, 13, 10, 0, 0, Math.PI * 2); c.fill();
      c.fillStyle = "#fff";
      c.beginPath(); c.arc(ex - 5, 39, 4.2, 0, Math.PI * 2); c.fill();
      c.beginPath(); c.arc(ex + 5, 48, 2.2, 0, Math.PI * 2); c.fill();
    });

    // Subtle mouth & blush
    c.fillStyle = "rgba(235,120,125,0.22)";
    c.beginPath(); c.ellipse(-52, 74, 18, 8, 0, 0, Math.PI * 2); c.fill();
    c.beginPath(); c.ellipse(52, 74, 18, 8, 0, 0, Math.PI * 2); c.fill();
    c.strokeStyle = "#b56a62";
    c.lineWidth = 2.6;
    c.beginPath(); c.arc(0, 96, 10, 0.2, Math.PI - 0.2); c.stroke();

    // Front bangs + side locks
    const hg = c.createLinearGradient(0, -130, 0, 210);
    hg.addColorStop(0, sample.hairHi);
    hg.addColorStop(0.45, sample.hair);
    hg.addColorStop(1, mixHex(sample.hair, "#120e18", 0.35));
    c.fillStyle = hg;
    c.beginPath();
    c.moveTo(-118, -10);
    c.bezierCurveTo(-116, -130, 116, -130, 118, -10);
    c.bezierCurveTo(106, 70, 96, 155, 84, 210);
    c.bezierCurveTo(78, 120, 74, 48, 66, 12);
    c.lineTo(38, 42); c.lineTo(24, 2); c.lineTo(-4, 46); c.lineTo(-24, 4); c.lineTo(-56, 40); c.lineTo(-68, 12);
    c.bezierCurveTo(-76, 56, -80, 125, -86, 210);
    c.bezierCurveTo(-98, 150, -108, 68, -118, -10);
    c.closePath();
    c.fill();

    // Hair halo highlight
    c.strokeStyle = "rgba(255,250,240,0.45)";
    c.lineWidth = 6;
    c.lineCap = "round";
    c.beginPath();
    c.arc(0, -18, 86, -Math.PI * 0.78, -Math.PI * 0.22);
    c.stroke();

    c.restore();

    // Rim light edge on cutout
    if (mode === "cutout") {
      c.globalCompositeOperation = "source-atop";
      const rim = c.createLinearGradient(0, 0, W, 0);
      rim.addColorStop(0, "rgba(255,248,235,0.28)");
      rim.addColorStop(0.14, "transparent");
      rim.addColorStop(0.86, "transparent");
      rim.addColorStop(1, "rgba(255,248,235,0.22)");
      c.fillStyle = rim;
      c.fillRect(0, 0, W, H);
    }

    return cv.toDataURL("image/png");
  }

  /* Auto-tinted abstract backdrop for SSR/UR/LR cutout cards */
  function makeTintedBackdrop(tint, tier) {
    const W = 630, H = 880;
    const cv = document.createElement("canvas");
    cv.width = W; cv.height = H;
    const c = cv.getContext("2d");
    const dark = mixHex(tint, "#111218", 0.76);
    const mid = mixHex(tint, "#1c1c28", 0.42);
    const light = mixHex(tint, "#fff4e4", 0.65);

    const bg = c.createLinearGradient(0, 0, W, H);
    bg.addColorStop(0, mid);
    bg.addColorStop(0.55, dark);
    bg.addColorStop(1, "#0d0e14");
    c.fillStyle = bg;
    c.fillRect(0, 0, W, H);

    // Light pool behind character head
    const pool = c.createRadialGradient(W * 0.5, H * 0.34, 10, W * 0.5, H * 0.34, W * 0.68);
    pool.addColorStop(0, mixHex(tint, "#fff8eb", 0.58));
    pool.addColorStop(0.38, tint);
    pool.addColorStop(1, "transparent");
    c.globalAlpha = tier === "lr" ? 0.62 : tier === "ur" ? 0.52 : 0.44;
    c.fillStyle = pool;
    c.fillRect(0, 0, W, H);

    // Subtle geometric architectural rings (quiet, editorial)
    c.globalAlpha = 0.22;
    c.strokeStyle = light;
    c.lineWidth = 1.2;
    [180, 235, 290].forEach(r => {
      c.beginPath();
      c.arc(W * 0.5, H * 0.34, r, 0, Math.PI * 2);
      c.stroke();
    });
    // Diagonal fine light beams
    c.globalAlpha = 0.14;
    c.fillStyle = light;
    for (let i = 0; i < 4; i++) {
      c.beginPath();
      const x = -80 + i * 210;
      c.moveTo(x, 0); c.lineTo(x + 65, 0); c.lineTo(x - 120, H); c.lineTo(x - 185, H);
      c.closePath();
      c.fill();
    }

    // Bottom calm vignette
    c.globalAlpha = 1;
    const vig = c.createLinearGradient(0, H * 0.52, 0, H);
    vig.addColorStop(0, "transparent");
    vig.addColorStop(1, "rgba(8, 9, 13, 0.88)");
    c.fillStyle = vig;
    c.fillRect(0, H * 0.52, W, H * 0.48);

    return cv.toDataURL("image/jpeg", 0.92);
  }

  const artCache = new Map();
  function getArt(sampleKey, mode) {
    const k = sampleKey + ":" + mode;
    if (!artCache.has(k)) artCache.set(k, makeArt(SAMPLES[sampleKey], mode));
    return artCache.get(k);
  }
  const bgCache = new Map();
  function getBackdrop(tint, tier) {
    const k = tint + ":" + tier;
    if (!bgCache.has(k)) bgCache.set(k, makeTintedBackdrop(tint, tier));
    return bgCache.get(k);
  }

  function filigreeSvg(tier) {
    if (tier !== "ur" && tier !== "lr") return "";
    const stroke = tier === "lr" ? "#ffe396" : "#ecc15c";
    const inner = tier === "lr"
      ? `<rect x="20" y="20" width="590" height="840" rx="14" stroke-width="1.6" stroke-opacity="0.72"/>
         <path d="M20 90 C20 44 44 20 90 20 M540 20 C586 20 610 44 610 90 M20 790 C20 836 44 860 90 860 M540 860 C586 860 610 836 610 790" stroke-width="2.4"/>
         <path d="M315 10 l7 10 -7 10 -7 -10z" fill="${stroke}"/>`
      : `<rect x="20" y="20" width="590" height="840" rx="14" stroke-width="1.2" stroke-opacity="0.45"/>
         <path d="M20 62 L20 20 L62 20 M568 20 L610 20 L610 62 M20 818 L20 860 L62 860 M568 860 L610 860 L610 818" stroke-width="2.2"/>`;
    return `<svg class="rcard__filigree" viewBox="0 0 630 880" fill="none" stroke="${stroke}" aria-hidden="true">${inner}</svg>`;
  }

  function motesHtml(tier) {
    if (tier !== "lr") return "";
    let out = '<div class="rcard__motes" aria-hidden="true">';
    for (let i = 0; i < 10; i++) {
      const l = 8 + (i * 37) % 84;
      const t = 44 + (i * 23) % 48;
      const d = 7 + (i * 7) % 4;
      const w = -(i * 0.85).toFixed(2);
      out += `<i style="left:${l}%;top:${t}%;--d:${d}s;--w:${w}s"></i>`;
    }
    return out + "</div>";
  }

  /* Subject-aware cover framing: ensures square/landscape cutouts fill the portrait plate nicely */
  function computeCutoutBox(aspect) {
    const [w, h] = aspect;
    const plateW = 630, plateH = 880;
    const scale = Math.max(plateW / w, plateH / h);
    const sw = Math.round(w * scale);
    const sh = Math.round(h * scale);
    const sx = Math.round((plateW - sw) / 2);
    const sy = Math.round((plateH - sh) * 0.18);
    return `--sx:${sx}px;--sy:${sy}px;--sw:${sw}px;--sh:${sh}px;`;
  }

  function buildCard({ variant, tierObj, sampleKey, useCutout, overrideName, extraClass = "", forcePop, forceBrokenBg = false, forceOldTint = false }) {
    const sample = SAMPLES[sampleKey];
    const tier = tierObj.key;
    const isHigh = tier === "ssr" || tier === "ur" || tier === "lr";
    const cut = isHigh && useCutout;
    const pop = forcePop !== undefined ? forcePop : (cut && (tier === "ur" || tier === "lr") && sample.headroom);
    const tint = forceOldTint ? "#6a3aa8" : sample.tint;
    const bgSrc = cut ? getBackdrop(tint, tier) : getArt(sampleKey, "full");
    const subjSrc = cut ? getArt(sampleKey, forceBrokenBg ? "brokenBg" : "cutout") : "";
    const name = overrideName || sample.name;
    const boxVars = computeCutoutBox(sample.aspect);
    const stars = Array.from({ length: Math.min(tierObj.stars, 5) }, () => "<i></i>").join("");

    let bodyHtml = "";
    if (variant === "a") {
      const mat = tier === "n" || tier === "r" || tier === "sr";
      bodyHtml = `
        <div class="rcard__clip">
          <div class="a-window">
            <img class="rcard__bg" src="${bgSrc}" alt="" draggable="false">
            <div class="rcard__sheen"></div>
            <div class="rcard__etch"></div>
            ${!mat ? '<div class="rcard__scrim"></div>' : ""}
          </div>
          <div class="rcard__paper"></div>
          <div class="rcard__glare"></div>
          <div class="rcard__rim"></div>
          ${filigreeSvg(tier)}
          ${motesHtml(tier)}
        </div>
        ${cut ? `<div class="rcard__subjwrap"><img class="rcard__subj" src="${subjSrc}" alt="" draggable="false"></div>` : ""}
        <div class="a-footer">
          <div class="a-titles">
            <div class="a-name">${name}</div>
            <div class="a-series">${sample.series}</div>
          </div>
          <div class="a-rank">
            <div class="a-tier">${tierObj.label}</div>
            ${tierObj.serial ? `<div class="a-serial">${tier === "lr" ? "LIMITED · " : ""}${tierObj.serial}</div>` : `<div class="a-stars" aria-hidden="true">${stars}</div>`}
          </div>
        </div>
      `;
    } else if (variant === "b") {
      bodyHtml = `
        <div class="rcard__clip">
          <img class="rcard__bg" src="${bgSrc}" alt="" draggable="false">
          <div class="rcard__sheen"></div>
          <div class="rcard__etch"></div>
          <div class="rcard__scrim"></div>
          <div class="rcard__glare"></div>
          <div class="rcard__rim"></div>
          ${filigreeSvg(tier)}
          ${motesHtml(tier)}
        </div>
        ${cut ? `<div class="rcard__subjwrap"><img class="rcard__subj" src="${subjSrc}" alt="" draggable="false"></div>` : ""}
        <div class="b-top">
          <span class="b-badge">${tierObj.label}</span>
          ${tierObj.serial ? `<span class="b-serial">${tier === "lr" ? "LIMITED · " : ""}${tierObj.serial}</span>` : ""}
        </div>
        <div class="b-bottom">
          <div class="b-series">${sample.series}</div>
          <div class="b-name">${name}</div>
        </div>
      `;
    } else {
      bodyHtml = `
        <div class="rcard__clip">
          <img class="rcard__bg" src="${bgSrc}" alt="" draggable="false">
          <div class="rcard__sheen"></div>
          <div class="rcard__etch"></div>
          <div class="rcard__scrim" style="height:240px;opacity:.65"></div>
          <div class="rcard__glare"></div>
          <div class="c-frame"></div>
          ${filigreeSvg(tier)}
          ${motesHtml(tier)}
        </div>
        ${cut ? `<div class="rcard__subjwrap"><img class="rcard__subj" src="${subjSrc}" alt="" draggable="false"></div>` : ""}
        <div class="c-plaque">
          <div style="min-width:0">
            <div class="c-plaque__name">${name}</div>
            <div class="c-plaque__series">${sample.series}</div>
          </div>
          <div class="c-plaque__tier">
            <span>${tierObj.label}</span>
            ${tierObj.serial ? `<span class="c-plaque__sub">${tierObj.serial}</span>` : ""}
          </div>
        </div>
      `;
    }

    return `
      <div class="rcard rcard--${variant} ${extraClass}" data-tier="${tier}" data-cut="${cut ? 1 : 0}" data-pop="${pop ? 1 : 0}" style="--tint:${tint};${boxVars}">
        <div class="rcard__tilt">
          <div class="rcard__face">
            <div class="rcard__plate">${bodyHtml}</div>
          </div>
        </div>
      </div>
    `;
  }

  /* Scale every 630x880 plate to its host width */
  function syncPlateScales() {
    document.querySelectorAll(".rcard").forEach(card => {
      const w = card.getBoundingClientRect().width;
      const plate = card.querySelector(".rcard__plate");
      if (plate && w > 0) plate.style.transform = `scale(${w / 630})`;
    });
  }

  function bindTilt(root) {
    root.querySelectorAll(".rcard").forEach(card => {
      card.addEventListener("pointermove", e => {
        const r = card.getBoundingClientRect();
        const px = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
        const py = Math.max(0, Math.min(1, (e.clientY - r.top) / r.height));
        card.classList.add("active");
        card.style.setProperty("--mx", `${(px * 100).toFixed(1)}%`);
        card.style.setProperty("--my", `${(py * 100).toFixed(1)}%`);
        card.style.setProperty("--rx", `${((py - 0.5) * -22).toFixed(2)}deg`);
        card.style.setProperty("--ry", `${((px - 0.5) * 22).toFixed(2)}deg`);
        card.style.setProperty("--ang", `${(px * 180 - 90).toFixed(1)}deg`);
        card.style.setProperty("--o", "0.88");
        card.style.setProperty("--dx", (px - 0.5).toFixed(3));
        card.style.setProperty("--dy", (py - 0.5).toFixed(3));
      });
      card.addEventListener("pointerleave", () => {
        card.classList.remove("active");
        ["--mx", "--my", "--rx", "--ry", "--ang", "--o", "--dx", "--dy"].forEach(p => card.style.removeProperty(p));
      });
    });
  }

  let currentSample = "crimson";
  let cutoutOn = true;
  let sizeVariant = "a";

  function renderAll() {
    document.querySelectorAll(".tier-grid").forEach(grid => {
      const variant = grid.dataset.variant;
      grid.innerHTML = TIERS.map(t => `
        <div class="tier-cell">
          ${buildCard({ variant, tierObj: t, sampleKey: currentSample, useCutout: cutoutOn })}
          <div class="tier-cell__meta">
            <span class="tier-cell__tier">${t.label}</span>
            <span class="tier-cell__desc">${t.desc}</span>
          </div>
        </div>
      `).join("");
      bindTilt(grid);
    });

    renderSizes();
    renderCutoutComparison();
    syncPlateScales();
  }

  function renderSizes() {
    const box = document.getElementById("size-showcase");
    const ur = TIERS[4], lr = TIERS[5], sr = TIERS[2];
    box.innerHTML = `
      <div class="size-col">
        <div class="size-home">${buildCard({ variant: sizeVariant, tierObj: ur, sampleKey: currentSample, useCutout: cutoutOn })}</div>
        <div class="size-col__label"><b>홈 미니</b> · 96px (UR)</div>
      </div>
      <div class="size-col">
        <div class="size-album">${buildCard({ variant: sizeVariant, tierObj: sr, sampleKey: currentSample, useCutout: cutoutOn, overrideName: "미카사 아커만 · 조사병단" })}</div>
        <div class="size-col__label"><b>앨범 그리드</b> · 156px (SR · 긴 이름)</div>
      </div>
      <div class="size-col">
        <div class="size-album">${buildCard({ variant: sizeVariant, tierObj: ur, sampleKey: "amber", useCutout: cutoutOn })}</div>
        <div class="size-col__label"><b>앨범 그리드</b> · 156px (UR · 정사각 원본)</div>
      </div>
      <div class="size-col">
        <div class="size-viewer">${buildCard({ variant: sizeVariant, tierObj: lr, sampleKey: currentSample, useCutout: cutoutOn })}</div>
        <div class="size-col__label"><b>크게 보기 뷰어</b> · 290px (LR)</div>
      </div>
    `;
    bindTilt(box);
    syncPlateScales();
  }

  function renderCutoutComparison() {
    const el = document.getElementById("cutout-compare");
    const ur = TIERS[4];
    const ssr = TIERS[3];
    el.innerHTML = `
      <div class="compare-case">
        <h3>1. 배경 분리에 실패한 이미지 (20장 중 9장)</h3>
        <p>기존에는 배경이 80~100% 남은 사각형 그대로 누끼로 올라가 UR/LR에서 상단 중앙에 네모난 혹이 튀어나옵니다. 품질 게이트로 걸러 원본 풀아트로 자동 전환합니다.</p>
        <div class="compare-pair">
          <div class="compare-item">
            <span class="compare-tag compare-tag--bad">BEFORE · 실패 누끼 강행</span>
            ${buildCard({ variant: "a", tierObj: ur, sampleKey: "indigo", useCutout: true, forcePop: true, forceBrokenBg: true, forceOldTint: true, extraClass: "broken-top-tab" })}
          </div>
          <div class="compare-item">
            <span class="compare-tag compare-tag--good">AFTER · 풀아트 자동 폴백</span>
            ${buildCard({ variant: "a", tierObj: ur, sampleKey: "indigo", useCutout: false, forcePop: false })}
          </div>
        </div>
      </div>

      <div class="compare-case">
        <h3>2. 가로/정사각 누끼의 하단 공백 (20장 중 7장)</h3>
        <p>기존에는 카드 폭만 맞추고 <code>top: 0</code>에 붙여 캐릭터가 상단에 매달리고 하단이 텅 빕니다. 피사체 비율에 맞춰 자동 확대·정렬하고, 그림 대표색으로 배경을 통일합니다.</p>
        <div class="compare-pair">
          <div class="compare-item">
            <span class="compare-tag compare-tag--bad">BEFORE · 상단 고정 + 보라 배경</span>
            ${buildCard({ variant: "a", tierObj: ssr, sampleKey: "amber", useCutout: true, forcePop: false, forceOldTint: true, extraClass: "broken-short" })}
          </div>
          <div class="compare-item">
            <span class="compare-tag compare-tag--good">AFTER · 자동 프레이밍 + 자동 틴트</span>
            ${buildCard({ variant: "a", tierObj: ssr, sampleKey: "amber", useCutout: true, forcePop: false })}
          </div>
        </div>
      </div>

      <div class="compare-case">
        <h3>3. 파편 제거 &amp; 안전한 머리만 돌출 (20장 중 18장 파편)</h3>
        <p>글자·말풍선 같은 작은 고립 조각을 누끼 단계에서 제거하고, 상단 여백이 충분한 캐릭터만 자연스럽게 프레임 위로 올립니다(40~60% 직각 자르기 제거).</p>
        <div class="compare-pair">
          <div class="compare-item">
            <span class="compare-tag compare-tag--bad">BEFORE · 40~60% 직각 자르기</span>
            ${buildCard({ variant: "a", tierObj: ur, sampleKey: "crimson", useCutout: true, forcePop: true, forceOldTint: true, extraClass: "broken-top-tab" })}
          </div>
          <div class="compare-item">
            <span class="compare-tag compare-tag--good">AFTER · 자연스러운 머리 돌출</span>
            ${buildCard({ variant: "a", tierObj: ur, sampleKey: "crimson", useCutout: true, forcePop: true })}
          </div>
        </div>
      </div>
    `;
    bindTilt(el);
    syncPlateScales();
  }

  document.querySelectorAll("[data-sample]").forEach(btn => {
    btn.addEventListener("click", () => {
      currentSample = btn.dataset.sample;
      document.querySelectorAll("[data-sample]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
      renderAll();
    });
  });
  document.querySelectorAll("[data-cutout-mode]").forEach(btn => {
    btn.addEventListener("click", () => {
      cutoutOn = btn.dataset.cutoutMode === "on";
      document.querySelectorAll("[data-cutout-mode]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
      renderAll();
    });
  });
  document.querySelectorAll("[data-size-variant]").forEach(btn => {
    btn.addEventListener("click", () => {
      sizeVariant = btn.dataset.sizeVariant;
      document.querySelectorAll("[data-size-variant]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
      renderSizes();
    });
  });

  window.addEventListener("resize", syncPlateScales);
  renderAll();
})();
