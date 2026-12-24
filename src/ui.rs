pub const MAIN_HTML: &str = r#"<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8" />
<style>
  :root {
    --matting: #F2F2F2;
    --border: #222222;
    --text: #222222;
    --muted: #666666;
    --menu-bg: rgba(255, 255, 255, 0.96);
    --menu-hover: rgba(0, 0, 0, 0.07);
    --menu-border: rgba(0, 0, 0, 0.12);
    --pad-top: 20px;
    --pad-x: 24px;
  }
  * { box-sizing: border-box; user-select: none; -webkit-user-select: none; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    overflow: hidden;
    background: var(--matting);
    font-family: "Segoe UI", "Yu Gothic UI", "Meiryo", sans-serif;
  }
  .frame {
    position: relative;
    width: 100%; height: 100%;
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
    padding: var(--pad-top) var(--pad-x) 0 var(--pad-x);
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--matting);
  }
  .media-stage {
    position: relative;
    width: 100%; height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  img, video {
    width: 100%; height: 100%;
    object-fit: contain;
    display: none;
    pointer-events: none;
  }
  .fill-mode img, .fill-mode video {
    object-fit: cover;
  }
  .empty-state {
    width: calc(100% - 24px);
    height: calc(100% - 24px);
    margin-bottom: 12px;
    border: 1px dashed rgba(128, 128, 128, 0.35);
    border-radius: 6px;
    background: rgba(128, 128, 128, 0.04);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    cursor: pointer;
    text-align: center;
    padding: 20px;
    color: var(--text);
  }
  .empty-icon { font-size: 36px; line-height: 1; margin-bottom: 4px; }
  .empty-title { font-size: 16px; font-weight: 600; }
  .empty-sub { font-size: 12px; color: var(--muted); }
  .empty-hint {
    font-size: 11.5px; color: var(--muted);
    margin-top: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgba(128, 128, 128, 0.08);
  }

  .top-controls {
    position: absolute;
    top: 10px; right: 10px;
    display: flex; gap: 6px;
    opacity: 0;
    transition: opacity 150ms ease;
    z-index: 30;
  }
  .top-controls.visible { opacity: 1; }
  .win-btn {
    width: 28px; height: 28px;
    border-radius: 50%;
    border: none;
    background: rgba(0, 0, 0, 0.58);
    color: #fff;
    font-size: 12px;
    cursor: pointer;
    display: flex; align-items: center; justify-content: center;
    backdrop-filter: blur(6px);
  }
  .win-btn:hover { background: rgba(0, 0, 0, 0.82); }

  .rz { position: absolute; z-index: 40; }
  .rz-n { top: 0; left: 8px; right: 8px; height: 5px; cursor: ns-resize; }
  .rz-w { top: 8px; bottom: 0; left: 0; width: 5px; cursor: ew-resize; }
  .rz-e { top: 8px; bottom: 0; right: 0; width: 5px; cursor: ew-resize; }
  .rz-nw { top: 0; left: 0; width: 8px; height: 8px; cursor: nwse-resize; }
  .rz-ne { top: 0; right: 0; width: 8px; height: 8px; cursor: nesw-resize; }

  .ctx-menu {
    position: fixed;
    min-width: 226px;
    background: var(--menu-bg);
    border: 1px solid var(--menu-border);
    border-radius: 8px;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.18);
    backdrop-filter: blur(12px);
    padding: 5px;
    display: none;
    z-index: 100;
    color: var(--text);
    font-size: 12.5px;
  }
  .ctx-menu.open { display: block; }
  .ctx-item {
    padding: 6px 10px;
    border-radius: 5px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .ctx-item:hover { background: var(--menu-hover); }
  .ctx-sep { height: 1px; background: var(--menu-border); margin: 4px 6px; }
  .ctx-label { font-size: 11px; color: var(--muted); padding: 4px 10px 2px; }
  .ctx-row { display: flex; gap: 4px; padding: 2px 6px 4px; flex-wrap: wrap; }
  .ctx-chip {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 999px;
    border: 1px solid var(--menu-border);
    background: transparent;
    color: var(--text);
    cursor: pointer;
  }
  .ctx-chip:hover { background: var(--menu-hover); }
  .ctx-chip.active {
    background: #2563EB;
    border-color: #2563EB;
    color: #fff;
  }

  .toast {
    position: absolute;
    bottom: 14px;
    left: 50%;
    transform: translateX(-50%) translateY(8px);
    background: rgba(17, 24, 39, 0.88);
    color: #fff;
    font-size: 12px;
    padding: 7px 14px;
    border-radius: 999px;
    backdrop-filter: blur(8px);
    opacity: 0;
    pointer-events: none;
    transition: opacity 180ms ease, transform 180ms ease;
    z-index: 90;
    white-space: nowrap;
  }
  .toast.show {
    opacity: 1;
    transform: translateX(-50%) translateY(0);
  }
</style>
</head>
<body>
  <div id="frame" class="frame">
    <div class="rz rz-n" data-dir="n"></div>
    <div class="rz rz-w" data-dir="w"></div>
    <div class="rz rz-e" data-dir="e"></div>
    <div class="rz rz-nw" data-dir="nw"></div>
    <div class="rz rz-ne" data-dir="ne"></div>

    <div id="topControls" class="top-controls">
      <button class="win-btn" id="minBtn" title="最小化">─</button>
      <button class="win-btn" id="closeBtn" title="閉じる">✕</button>
    </div>

    <div id="stage" class="media-stage">
      <img id="imgEl" alt="" />
      <video id="vidEl" playsinline></video>
      <div id="emptyState" class="empty-state">
        <div class="empty-icon">🖼 🎬</div>
        <div class="empty-title">画像・動画をここにドロップ</div>
        <div class="empty-sub">またはクリックしてファイルを選択 / 右クリックでメニュー</div>
        <div class="empty-hint">💡 下の白いフレーム上端（またはウィンドウ上端）にデスクトップマスコットを腰掛けさせられます</div>
      </div>
    </div>
    <div id="toast" class="toast"></div>
  </div>

  <div id="ctxMenu" class="ctx-menu">
    <div class="ctx-item" data-cmd="open_file"><span>ファイルを開く...</span><span style="opacity:.55">Ctrl+O</span></div>
    <div class="ctx-item" data-cmd="open_folder"><span>フォルダを開く...</span><span style="opacity:.55">Ctrl+Shift+O</span></div>
    <div class="ctx-sep"></div>
    <div class="ctx-label">フレームデザイン</div>
    <div class="ctx-row" id="themeChips">
      <button class="ctx-chip" data-theme="polaroid">チェキ風</button>
      <button class="ctx-chip" data-theme="white">ホワイト</button>
      <button class="ctx-chip" data-theme="dark">ダーク</button>
      <button class="ctx-chip" data-theme="minimal">ミニマル</button>
    </div>
    <div class="ctx-label">表示モード</div>
    <div class="ctx-row" id="stretchChips">
      <button class="ctx-chip" data-stretch="fit">余白あり</button>
      <button class="ctx-chip" data-stretch="fill">枠いっぱい</button>
    </div>
    <div class="ctx-label">下部フレームの高さ</div>
    <div class="ctx-row" id="ledgeChips">
      <button class="ctx-chip" data-ledge="48">48px</button>
      <button class="ctx-chip" data-ledge="58">58px</button>
      <button class="ctx-chip" data-ledge="68">68px</button>
      <button class="ctx-chip" data-ledge="84">84px</button>
      <button class="ctx-chip" data-ledge="100">100px</button>
    </div>
    <div class="ctx-sep"></div>
    <div class="ctx-item" data-cmd="snap_aspect"><span>メディアの縦横比に合わせる</span></div>
    <div class="ctx-item" data-cmd="capture_copy"><span>📷 スクショをコピー (共有)</span><span style="opacity:.55">Ctrl+S</span></div>
    <div class="ctx-item" data-cmd="capture_save"><span>💾 スクショをPNG保存...</span><span style="opacity:.55">Ctrl+Shift+S</span></div>
    <div class="ctx-item" data-cmd="toggle_capture_margin"><span>スクショに周囲余白を含める</span><span id="marginCheck"></span></div>
    <div class="ctx-item" data-cmd="toggle_exif"><span>Exif情報を表示</span><span id="exifCheck"></span></div>
    <div class="ctx-item" data-cmd="toggle_slideshow"><span>スライドショー</span><span id="slideshowCheck"></span></div>
    <div class="ctx-item" data-cmd="toggle_topmost"><span>常に最前面に表示</span><span id="topmostCheck"></span></div>
    <div class="ctx-sep"></div>
    <div class="ctx-item" data-cmd="close"><span>終了</span><span style="opacity:.55">Esc</span></div>
  </div>

<script>
  const send = (msg) => window.ipc.postMessage(JSON.stringify(msg));
  const frame = document.getElementById('frame');
  const stage = document.getElementById('stage');
  const imgEl = document.getElementById('imgEl');
  const vidEl = document.getElementById('vidEl');
  const emptyState = document.getElementById('emptyState');
  const topControls = document.getElementById('topControls');
  const ctxMenu = document.getElementById('ctxMenu');

  let currentKind = null;
  let currentSettings = {};
  let currentExifHasSpecs = false;
  let dragStart = null;

  document.addEventListener('mouseenter', () => send({ type: 'hover', value: true }));
  document.addEventListener('mouseleave', () => send({ type: 'hover', value: false }));

  document.querySelectorAll('.rz').forEach(el => {
    el.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      send({ type: 'resize', dir: el.dataset.dir });
    });
  });

  document.getElementById('minBtn').addEventListener('click', (e) => {
    e.stopPropagation();
    send({ type: 'minimize' });
  });
  document.getElementById('closeBtn').addEventListener('click', (e) => {
    e.stopPropagation();
    send({ type: 'close' });
  });

  frame.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('.win-btn') || e.target.closest('.ctx-menu') || e.target.closest('.rz')) return;
    ctxMenu.classList.remove('open');
    if (!e.target.closest('#emptyState')) {
      send({ type: 'drag' });
    }
  });

  emptyState.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    dragStart = { x: e.clientX, y: e.clientY };
  });

  emptyState.addEventListener('mouseup', (e) => {
    if (e.button !== 0 || !dragStart) return;
    const dist = Math.hypot(e.clientX - dragStart.x, e.clientY - dragStart.y);
    dragStart = null;
    if (dist < 4) send({ type: 'open_file' });
  });

  emptyState.addEventListener('mousemove', (e) => {
    if (e.buttons === 1 && dragStart) {
      const dist = Math.hypot(e.clientX - dragStart.x, e.clientY - dragStart.y);
      if (dist >= 5) {
        dragStart = null;
        send({ type: 'drag' });
      }
    }
  });

  frame.addEventListener('dblclick', (e) => {
    if (e.target.closest('.win-btn') || e.target.closest('.ctx-menu')) return;
    send({ type: 'toggle_play' });
  });

  document.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    openContextMenuAt(e.clientX, e.clientY);
  });

  document.addEventListener('mousedown', (e) => {
    if (!e.target.closest('.ctx-menu')) {
      ctxMenu.classList.remove('open');
    }
  });

  function openContextMenuAt(x, y) {
    ctxMenu.classList.add('open');
    const mw = ctxMenu.offsetWidth;
    const mh = ctxMenu.offsetHeight;
    const px = Math.min(x, window.innerWidth - mw - 6);
    const py = Math.min(y, window.innerHeight - mh - 6);
    ctxMenu.style.left = Math.max(6, px) + 'px';
    ctxMenu.style.top = Math.max(6, py) + 'px';
  }

  ctxMenu.querySelectorAll('.ctx-item').forEach(el => {
    el.addEventListener('click', () => {
      const cmd = el.dataset.cmd;
      ctxMenu.classList.remove('open');
      if (cmd === 'snap_aspect') {
        const w = currentKind === 'image' ? imgEl.naturalWidth : vidEl.videoWidth;
        const h = currentKind === 'image' ? imgEl.naturalHeight : vidEl.videoHeight;
        if (w > 0 && h > 0) send({ type: 'snap_aspect', width: w, height: h });
      } else {
        send({ type: cmd });
      }
    });
  });

  document.querySelectorAll('#themeChips .ctx-chip').forEach(b => {
    b.addEventListener('click', () => {
      send({ type: 'set_theme', theme: b.dataset.theme });
      ctxMenu.classList.remove('open');
    });
  });

  document.querySelectorAll('#stretchChips .ctx-chip').forEach(b => {
    b.addEventListener('click', () => {
      send({ type: 'set_stretch', stretch: b.dataset.stretch });
      ctxMenu.classList.remove('open');
    });
  });

  document.querySelectorAll('#ledgeChips .ctx-chip').forEach(b => {
    b.addEventListener('click', () => {
      send({ type: 'set_ledge_height', height: Number(b.dataset.ledge) });
      ctxMenu.classList.remove('open');
    });
  });

  imgEl.addEventListener('load', () => {
    if (!currentExifHasSpecs && imgEl.naturalWidth > 0) {
      send({ type: 'media_dims', specs: `${imgEl.naturalWidth} × ${imgEl.naturalHeight}` });
    }
  });

  vidEl.addEventListener('loadedmetadata', () => {
    send({ type: 'video_progress', pos: vidEl.currentTime || 0, dur: vidEl.duration || 0, playing: !vidEl.paused });
    if (vidEl.videoWidth > 0) {
      const d = vidEl.duration || 0;
      const s = Math.floor(d);
      const durStr = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
      send({ type: 'media_dims', specs: `${vidEl.videoWidth} × ${vidEl.videoHeight}  ${durStr}` });
    }
  });
  vidEl.addEventListener('timeupdate', () => {
    send({ type: 'video_progress', pos: vidEl.currentTime || 0, dur: vidEl.duration || 0, playing: !vidEl.paused });
  });
  vidEl.addEventListener('play', () => send({ type: 'video_state', playing: true }));
  vidEl.addEventListener('pause', () => send({ type: 'video_state', playing: false }));
  vidEl.addEventListener('ended', () => send({ type: 'video_ended' }));

  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.shiftKey && e.code === 'KeyO') { e.preventDefault(); send({ type: 'open_folder' }); }
    else if (e.ctrlKey && e.code === 'KeyO') { e.preventDefault(); send({ type: 'open_file' }); }
    else if (e.ctrlKey && e.shiftKey && e.code === 'KeyS') { e.preventDefault(); send({ type: 'capture_save' }); }
    else if (e.ctrlKey && e.code === 'KeyS') { e.preventDefault(); send({ type: 'capture_copy' }); }
    else if (e.code === 'Space') { e.preventDefault(); send({ type: 'toggle_play' }); }
    else if (e.code === 'ArrowLeft') { e.preventDefault(); send({ type: 'prev' }); }
    else if (e.code === 'ArrowRight') { e.preventDefault(); send({ type: 'next' }); }
    else if (e.code === 'ArrowUp') { e.preventDefault(); send({ type: 'volume_delta', delta: 0.05 }); }
    else if (e.code === 'ArrowDown') { e.preventDefault(); send({ type: 'volume_delta', delta: -0.05 }); }
    else if (e.code === 'KeyM') { e.preventDefault(); send({ type: 'toggle_mute' }); }
    else if (e.code === 'KeyF') {
      e.preventDefault();
      send({ type: 'set_stretch', stretch: currentSettings.stretch === 'fit' ? 'fill' : 'fit' });
    }
    else if (e.code === 'Escape') {
      if (ctxMenu.classList.contains('open')) ctxMenu.classList.remove('open');
      else send({ type: 'close' });
    }
  });

  window.__applySettings = (s) => {
    currentSettings = s;
    const root = document.documentElement.style;
    if (s.theme === 'white') {
      root.setProperty('--matting', '#FFFFFF');
      root.setProperty('--border', '#222222');
      root.setProperty('--text', '#222222');
      root.setProperty('--muted', '#666666');
      root.setProperty('--menu-bg', 'rgba(255,255,255,0.96)');
      root.setProperty('--menu-hover', 'rgba(0,0,0,0.07)');
      root.setProperty('--menu-border', 'rgba(0,0,0,0.12)');
    } else if (s.theme === 'dark') {
      root.setProperty('--matting', '#1E1E1E');
      root.setProperty('--border', '#444444');
      root.setProperty('--text', '#ECECEC');
      root.setProperty('--muted', '#AAAAAA');
      root.setProperty('--menu-bg', 'rgba(34,34,34,0.96)');
      root.setProperty('--menu-hover', 'rgba(255,255,255,0.10)');
      root.setProperty('--menu-border', 'rgba(255,255,255,0.14)');
    } else if (s.theme === 'minimal') {
      root.setProperty('--matting', '#111111');
      root.setProperty('--border', '#222222');
      root.setProperty('--text', '#ECECEC');
      root.setProperty('--muted', '#AAAAAA');
      root.setProperty('--menu-bg', 'rgba(34,34,34,0.96)');
      root.setProperty('--menu-hover', 'rgba(255,255,255,0.10)');
      root.setProperty('--menu-border', 'rgba(255,255,255,0.14)');
    } else {
      root.setProperty('--matting', '#F2F2F2');
      root.setProperty('--border', '#222222');
      root.setProperty('--text', '#222222');
      root.setProperty('--muted', '#666666');
      root.setProperty('--menu-bg', 'rgba(255,255,255,0.96)');
      root.setProperty('--menu-hover', 'rgba(0,0,0,0.07)');
      root.setProperty('--menu-border', 'rgba(0,0,0,0.12)');
    }

    const isFill = s.stretch === 'fill' || s.theme === 'minimal';
    root.setProperty('--pad-top', isFill ? '0px' : '20px');
    root.setProperty('--pad-x', isFill ? '0px' : '24px');
    stage.classList.toggle('fill-mode', isFill);

    vidEl.volume = s.volume;
    vidEl.muted = s.muted;
    vidEl.loop = s.loop_media;

    document.querySelectorAll('#themeChips .ctx-chip').forEach(b => b.classList.toggle('active', b.dataset.theme === s.theme));
    document.querySelectorAll('#stretchChips .ctx-chip').forEach(b => b.classList.toggle('active', b.dataset.stretch === s.stretch));
    document.querySelectorAll('#ledgeChips .ctx-chip').forEach(b => b.classList.toggle('active', Number(b.dataset.ledge) === Math.round(s.ledge_height)));
    document.getElementById('exifCheck').textContent = s.show_exif ? '✓' : '';
    document.getElementById('marginCheck').textContent = s.capture_with_margin ? '✓' : '';
    document.getElementById('slideshowCheck').textContent = s.slideshow ? '✓' : '';
    document.getElementById('topmostCheck').textContent = s.always_on_top ? '✓' : '';
  };

  window.__setHover = (visible) => {
    topControls.classList.toggle('visible', visible);
  };

  window.__loadMedia = (url, kind, hasExifSpecs) => {
    currentKind = kind;
    currentExifHasSpecs = !!hasExifSpecs;
    emptyState.style.display = 'none';
    if (kind === 'image') {
      vidEl.pause();
      vidEl.removeAttribute('src');
      vidEl.load();
      vidEl.style.display = 'none';
      imgEl.src = url;
      imgEl.style.display = 'block';
    } else {
      imgEl.style.display = 'none';
      imgEl.removeAttribute('src');
      vidEl.src = url;
      vidEl.style.display = 'block';
      vidEl.volume = currentSettings.volume ?? 0.7;
      vidEl.muted = currentSettings.muted ?? false;
      vidEl.loop = currentSettings.loop_media ?? true;
      vidEl.play().catch(() => {});
    }
  };

  window.__toggleVideoPlay = () => {
    if (currentKind !== 'video') return;
    if (vidEl.paused) vidEl.play().catch(() => {});
    else vidEl.pause();
  };

  window.__seekVideo = (sec) => {
    if (currentKind === 'video' && isFinite(sec)) {
      vidEl.currentTime = sec;
    }
  };

  let toastTimer = null;
  window.__showToast = (msg) => {
    const t = document.getElementById('toast');
    t.textContent = msg;
    t.classList.add('show');
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.remove('show'), 2600);
  };

  window.__setCaptureMode = (active) => {
    if (active) {
      topControls.style.transition = 'none';
      topControls.classList.remove('visible');
      ctxMenu.classList.remove('open');
      document.getElementById('toast').classList.remove('show');
    } else {
      topControls.style.transition = '';
    }
  };

  window.__openMenuFromFooter = () => {
    openContextMenuAt(window.innerWidth - 236, window.innerHeight - 320);
  };
</script>
</body>
</html>
"#;

pub const FOOTER_HTML: &str = r#"<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8" />
<style>
  :root {
    --footer-bg: #FFFFFF;
    --border: #222222;
    --text: #222222;
    --muted: #666666;
    --btn-hover: rgba(0, 0, 0, 0.08);
    --accent: #2563EB;
  }
  * { box-sizing: border-box; user-select: none; -webkit-user-select: none; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    overflow: hidden;
    background: var(--footer-bg);
    font-family: "Segoe UI", "Yu Gothic UI", "Meiryo", sans-serif;
  }
  .footer {
    position: relative;
    width: 100%; height: 100%;
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: var(--footer-bg);
    padding: 6px 24px;
    display: flex;
    align-items: center;
  }
  .exif-info {
    position: absolute;
    inset: 0 24px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    opacity: 1;
    transition: opacity 150ms ease;
    pointer-events: none;
  }
  .exif-info.hidden { opacity: 0; }
  .exif-left {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
  }
  .exif-camera {
    font-size: 12.5px;
    font-weight: 600;
    letter-spacing: 0.03em;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .exif-lens {
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 1px;
  }
  .exif-right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: center;
    flex-shrink: 0;
  }
  .exif-specs {
    font-size: 11.5px;
    font-weight: 500;
    letter-spacing: 0.03em;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .exif-date {
    font-size: 10.5px;
    color: var(--muted);
    margin-top: 1px;
    font-variant-numeric: tabular-nums;
  }

  .controls {
    position: relative;
    width: 100%;
    opacity: 0;
    pointer-events: none;
    transition: opacity 150ms ease;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .controls.visible {
    opacity: 1;
    pointer-events: auto;
  }
  .seek-row {
    display: none;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--muted);
  }
  .seek-row.active { display: flex; }
  .transport-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .btn {
    border: none;
    background: transparent;
    color: var(--text);
    font-size: 13px;
    padding: 4px 7px;
    border-radius: 5px;
    cursor: pointer;
    line-height: 1;
  }
  .btn:hover { background: var(--btn-hover); }
  .btn.active {
    background: rgba(37, 99, 235, 0.14);
    color: var(--accent);
  }
  .status {
    flex: 1;
    text-align: center;
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    padding: 0 8px;
  }
  input[type="range"] {
    accent-color: var(--accent);
    cursor: pointer;
    height: 4px;
  }
  #seekSlider { flex: 1; }
  #volSlider { width: 64px; display: none; }
  #volSlider.active { display: block; }
  #muteBtn { display: none; }
  #muteBtn.active { display: inline-flex; }
</style>
</head>
<body>
  <div id="footer" class="footer">
    <div id="exifInfo" class="exif-info">
      <div class="exif-left">
        <div id="exifCamera" class="exif-camera">MascotPlayer</div>
        <div id="exifLens" class="exif-lens"></div>
      </div>
      <div class="exif-right">
        <div id="exifSpecs" class="exif-specs"></div>
        <div id="exifDate" class="exif-date"></div>
      </div>
    </div>

    <div id="controls" class="controls">
      <div id="seekRow" class="seek-row">
        <span id="curTime">00:00</span>
        <input id="seekSlider" type="range" min="0" max="100" step="0.1" value="0" />
        <span id="totTime">00:00</span>
      </div>
      <div class="transport-row">
        <div class="group">
          <button class="btn" id="prevBtn" title="前へ (Left)">⏮</button>
          <button class="btn" id="playBtn" title="再生 / 一時停止 (Space)">▶</button>
          <button class="btn" id="nextBtn" title="次へ (Right)">⏭</button>
        </div>
        <div id="statusText" class="status">画像・動画をドロップして再生</div>
        <div class="group">
          <button class="btn" id="muteBtn" title="ミュート (M)">🔊</button>
          <input id="volSlider" type="range" min="0" max="1" step="0.02" value="0.7" />
          <button class="btn" id="loopBtn" title="ループ再生">🔁</button>
          <button class="btn" id="shotBtn" title="スクショをコピー (Ctrl+S)">📷</button>
          <button class="btn" id="openBtn" title="ファイルを開く (Ctrl+O)">📂</button>
          <button class="btn" id="menuBtn" title="メニュー">☰</button>
        </div>
      </div>
    </div>
  </div>

<script>
  const send = (msg) => window.ipc.postMessage(JSON.stringify(msg));
  const footer = document.getElementById('footer');
  const exifInfoEl = document.getElementById('exifInfo');
  const exifCamera = document.getElementById('exifCamera');
  const exifLens = document.getElementById('exifLens');
  const exifSpecs = document.getElementById('exifSpecs');
  const exifDate = document.getElementById('exifDate');
  const controls = document.getElementById('controls');
  const seekRow = document.getElementById('seekRow');
  const seekSlider = document.getElementById('seekSlider');
  const curTime = document.getElementById('curTime');
  const totTime = document.getElementById('totTime');
  const playBtn = document.getElementById('playBtn');
  const statusText = document.getElementById('statusText');
  const muteBtn = document.getElementById('muteBtn');
  const volSlider = document.getElementById('volSlider');
  const loopBtn = document.getElementById('loopBtn');

  let draggingSeek = false;
  let showExif = true;
  let isHovered = false;

  function refreshVisibility() {
    controls.classList.toggle('visible', isHovered);
    exifInfoEl.classList.toggle('hidden', isHovered || !showExif);
  }

  document.addEventListener('mouseenter', () => send({ type: 'hover', value: true }));
  document.addEventListener('mouseleave', () => send({ type: 'hover', value: false }));

  footer.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('button') || e.target.closest('input')) return;
    send({ type: 'drag_footer' });
  });

  document.getElementById('prevBtn').addEventListener('click', () => send({ type: 'prev' }));
  playBtn.addEventListener('click', () => send({ type: 'toggle_play' }));
  document.getElementById('nextBtn').addEventListener('click', () => send({ type: 'next' }));
  muteBtn.addEventListener('click', () => send({ type: 'toggle_mute' }));
  loopBtn.addEventListener('click', () => send({ type: 'toggle_loop' }));
  document.getElementById('shotBtn').addEventListener('click', () => send({ type: 'capture_copy' }));
  document.getElementById('openBtn').addEventListener('click', () => send({ type: 'open_file' }));
  document.getElementById('menuBtn').addEventListener('click', () => send({ type: 'open_menu' }));

  volSlider.addEventListener('input', () => {
    send({ type: 'set_volume', volume: Number(volSlider.value) });
  });

  seekSlider.addEventListener('mousedown', () => { draggingSeek = true; });
  seekSlider.addEventListener('mouseup', () => {
    draggingSeek = false;
    send({ type: 'seek', pos: Number(seekSlider.value) });
  });
  seekSlider.addEventListener('input', () => {
    curTime.textContent = fmt(Number(seekSlider.value));
  });

  function fmt(sec) {
    if (!isFinite(sec) || sec < 0) return '00:00';
    const s = Math.floor(sec);
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const pad = (n) => String(n).padStart(2, '0');
    return h > 0 ? `${h}:${pad(m)}:${pad(r)}` : `${pad(m)}:${pad(r)}`;
  }

  window.__setHover = (visible) => {
    isHovered = visible;
    refreshVisibility();
  };

  window.__setCaptureMode = (active) => {
    if (active) {
      controls.style.transition = 'none';
      exifInfoEl.style.transition = 'none';
      controls.classList.remove('visible');
      exifInfoEl.classList.toggle('hidden', !showExif);
    } else {
      controls.style.transition = '';
      exifInfoEl.style.transition = '';
      refreshVisibility();
    }
  };

  window.__applyTheme = (theme, exifEnabled) => {
    showExif = exifEnabled;
    const root = document.documentElement.style;
    if (theme === 'dark') {
      root.setProperty('--footer-bg', '#252525');
      root.setProperty('--border', '#444444');
      root.setProperty('--text', '#ECECEC');
      root.setProperty('--muted', '#AAAAAA');
      root.setProperty('--btn-hover', 'rgba(255,255,255,0.10)');
    } else {
      root.setProperty('--footer-bg', '#FFFFFF');
      root.setProperty('--border', '#222222');
      root.setProperty('--text', '#222222');
      root.setProperty('--muted', '#666666');
      root.setProperty('--btn-hover', 'rgba(0,0,0,0.08)');
    }
    refreshVisibility();
  };

  window.__setExif = (exif, name, isVideo) => {
    if (!isVideo) {
      exifCamera.textContent = (exif && exif.camera) ? exif.camera : name;
      exifLens.textContent = (exif && exif.lens) ? exif.lens : ((exif && exif.camera) ? name : '');
      exifSpecs.textContent = (exif && exif.specs) ? exif.specs : '';
      exifDate.textContent = (exif && exif.date) ? exif.date : '';
    } else {
      exifCamera.textContent = name;
      exifLens.textContent = 'VIDEO';
      exifSpecs.textContent = '';
      exifDate.textContent = '';
    }
  };

  window.__setSpecs = (specs) => {
    exifSpecs.textContent = specs;
  };

  window.__updateState = (st) => {
    statusText.textContent = st.status;
    seekRow.classList.toggle('active', st.is_video);
    muteBtn.classList.toggle('active', st.is_video);
    volSlider.classList.toggle('active', st.is_video);
    playBtn.textContent = st.is_playing ? '⏸' : '▶';
    loopBtn.classList.toggle('active', st.loop_media);
    muteBtn.textContent = (st.muted || st.volume <= 0.001) ? '🔇' : '🔊';
    volSlider.value = st.volume;
  };

  window.__updateProgress = (pos, dur) => {
    if (draggingSeek) return;
    if (dur > 0) {
      seekSlider.max = dur;
      seekSlider.value = Math.min(pos, dur);
      curTime.textContent = fmt(pos);
      totTime.textContent = fmt(dur);
    } else {
      seekSlider.max = 100;
      seekSlider.value = 0;
      curTime.textContent = '00:00';
      totTime.textContent = '00:00';
    }
  };
</script>
</body>
</html>
"#;
