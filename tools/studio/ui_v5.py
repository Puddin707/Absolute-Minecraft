"""Self-contained HTML/CSS/JS + Multi-Texture WebGL1 3D Block/Entity/Animation Viewer for Horizon Mod Port Studio v5.5."""

DASHBOARD_HTML_V5 = r"""<!DOCTYPE html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Horizon Mod Port Studio v8.5</title>
<style>
  :root {
    --bg: #0b1020; --panel: #131b31; --panel2: #1a2442; --border: #26345d;
    --text: #e6ecf8; --muted: #93a3c7; --accent: #38bdf8;
    --pass: #22c55e; --pass-bg: rgba(34,197,94,.14);
    --fail: #ef4444; --fail-bg: rgba(239,68,68,.15);
    --warn: #f59e0b; --warn-bg: rgba(245,158,11,.15);
    --info: #64748b; --info-bg: rgba(100,116,139,.18);
  }
  * { box-sizing: border-box; }
  body { margin: 0; font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; background: var(--bg); color: var(--text); }
  header {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px;
    padding: 11px 18px; background: var(--panel); border-bottom: 1px solid var(--border);
    position: sticky; top: 0; z-index: 20;
  }
  .brand { display: flex; align-items: center; gap: 9px; font-weight: 700; font-size: 15.5px; }
  .brand .tag { font-size: 10.5px; padding: 2px 8px; border-radius: 999px; background: rgba(56,189,248,.16); color: var(--accent); letter-spacing: .5px; }
  .controls { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  select, input[type=text], button {
    background: var(--panel2); color: var(--text); border: 1px solid var(--border);
    border-radius: 8px; padding: 6.5px 10px; font-size: 12.5px; outline: none;
  }
  select:focus, input[type=text]:focus { border-color: var(--accent); }
  button { cursor: pointer; font-weight: 600; transition: .15s; white-space: nowrap; }
  button:hover { border-color: var(--accent); background: #223059; }
  button.primary { background: #0284c7; border-color: #38bdf8; color: #fff; }
  button.primary:hover { background: #0369a1; }
  button.good { background: #15803d; border-color: #22c55e; color: #fff; }
  button.good:hover { background: #166534; }
  button.mini { padding: 3px 8px; font-size: 11px; border-radius: 6px; }
  main { max-width: 1480px; margin: 0 auto; padding: 16px 20px 60px; }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 11px; margin-bottom: 13px; }
  .kpi { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 11px 14px; }
  .kpi .label { font-size: 11.5px; color: var(--muted); margin-bottom: 4px; }
  .kpi .val { font-size: 24px; font-weight: 800; }
  .kpi .sub { font-size: 11px; color: var(--muted); margin-top: 3px; }
  .bar-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 12px 15px; margin-bottom: 15px; }
  .bar-head { display: flex; justify-content: space-between; font-size: 13px; margin-bottom: 7px; flex-wrap: wrap; gap: 6px; }
  .bar { height: 11px; background: #1e293b; border-radius: 999px; overflow: hidden; display: flex; }
  .bar-pass { background: var(--pass); height: 100%; transition: width .3s; }
  .cov-strip { display: flex; flex-wrap: wrap; gap: 7px; margin-top: 9px; }
  .cov-chip { font-size: 11.5px; padding: 4px 10px; border-radius: 8px; background: var(--panel2); border: 1px solid var(--border); display: inline-flex; align-items: center; gap: 5px; }
  .cov-chip b { font-weight: 800; }
  .cov-low { border-color: rgba(239,68,68,.55); color: #fca5a5; }
  .cov-mid { border-color: rgba(245,158,11,.55); color: #fcd34d; }
  .cov-hi  { border-color: rgba(34,197,94,.55); color: #86efac; }
  .tabs { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 13px; }
  .tab { padding: 6.5px 11px; border-radius: 8px; background: var(--panel); border: 1px solid var(--border); font-size: 12.5px; cursor: pointer; color: var(--muted); display: flex; align-items: center; gap: 6px; }
  .tab.active { background: var(--panel2); border-color: var(--accent); color: var(--text); font-weight: 700; }
  .tab.catalog-tab { border-color: rgba(56,189,248,.48); color: #7dd3fc; }
  .badge { font-size: 11px; padding: 1px 7px; border-radius: 999px; font-weight: 700; }
  .b-fail { background: var(--fail-bg); color: var(--fail); }
  .b-warn { background: var(--warn-bg); color: var(--warn); }
  .b-pass { background: var(--pass-bg); color: var(--pass); }
  .b-info { background: var(--info-bg); color: var(--muted); }
  .toolbar { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: space-between; margin-bottom: 11px; }
  .toolbar input[type=text] { min-width: 240px; flex: 1; max-width: 420px; }
  .table-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; overflow: hidden; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; padding: 10px 12px; background: var(--panel2); color: var(--muted); font-weight: 600; border-bottom: 1px solid var(--border); }
  td { padding: 10px 12px; border-bottom: 1px solid rgba(38,52,93,.55); vertical-align: top; }
  tr:last-child td { border-bottom: none; }
  tr.row-fail { background: rgba(239,68,68,.06); }
  tr.row-warn { background: rgba(245,158,11,.05); }
  .pill { display: inline-block; padding: 2px 8px; border-radius: 999px; font-size: 11px; font-weight: 800; text-transform: uppercase; letter-spacing: .4px; }
  .p-pass { background: var(--pass-bg); color: var(--pass); }
  .p-fail { background: var(--fail-bg); color: var(--fail); }
  .p-warn { background: var(--warn-bg); color: var(--warn); }
  .p-info { background: var(--info-bg); color: var(--muted); }
  code { font-family: ui-monospace, Consolas, monospace; font-size: 11.5px; background: rgba(15,23,42,.8); padding: 2px 6px; border-radius: 5px; color: #cbd5e1; word-break: break-word; }
  .loc { color: var(--accent); font-size: 11.5px; margin-top: 4px; display: inline-block; cursor: pointer; text-decoration: underline dotted; }
  .loc:hover { color: #7dd3fc; }
  .sug { color: #86efac; font-size: 11.5px; margin-top: 4px; display: block; }
  .det { color: var(--muted); font-size: 11.5px; margin-top: 4px; display: block; }
  .empty { padding: 36px; text-align: center; color: var(--muted); }
  .pixel-icon { image-rendering: pixelated; object-fit: contain; background: rgba(15,23,42,.7); border: 1px solid rgba(148,163,184,.2); border-radius: 6px; }
  .row-title-flex { display: flex; align-items: flex-start; gap: 9px; }
  .row-actions { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }
  .diff-icons { display: inline-flex; align-items: center; gap: 6px; margin-top: 5px; padding: 4px 8px; border-radius: 8px; background: rgba(15,23,42,.75); border: 1px solid var(--border); font-size: 11px; color: var(--muted); }

  /* Visual Catalog & Batch Port Workbench */
  .cat-bar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; justify-content: space-between; margin-bottom: 10px; background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 10px 14px; }
  .cat-pills { display: flex; flex-wrap: wrap; gap: 6px; }
  .batch-bar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; justify-content: space-between; margin-bottom: 11px; background: rgba(21,128,61,.14); border: 1px solid rgba(34,197,94,.38); border-radius: 10px; padding: 8px 13px; font-size: 12.5px; }
  .cat-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(242px, 1fr)); gap: 11px; }
  .vcard { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 10px 12px; display: flex; flex-direction: column; gap: 7px; transition: .15s; position: relative; }
  .vcard:hover { border-color: var(--accent); transform: translateY(-1px); }
  .vcard.ported { border-color: rgba(34,197,94,.36); }
  .vcard.missing { border-color: rgba(239,68,68,.32); }
  .vcard.selected { border-color: #22c55e; box-shadow: 0 0 0 1px #22c55e inset; }
  .vcard-head { display: flex; align-items: center; gap: 9px; }
  .vcard-chk { position: absolute; top: 9px; right: 9px; transform: scale(1.15); cursor: pointer; }
  .vcard-icon { width: 42px; height: 42px; flex: 0 0 42px; image-rendering: pixelated; object-fit: contain; background: #0f172a; border: 1px solid var(--border); border-radius: 8px; padding: 3px; }
  .vcard-placeholder { width: 42px; height: 42px; flex: 0 0 42px; display: flex; align-items: center; justify-content: center; background: #0f172a; border: 1px solid var(--border); border-radius: 8px; font-size: 18px; }
  .vcard-title { font-weight: 700; font-size: 13px; line-height: 1.25; padding-right: 18px; overflow: hidden; text-overflow: ellipsis; }
  .vcard-id { font-family: ui-monospace, Consolas, monospace; font-size: 11px; color: var(--muted); word-break: break-all; }
  .vcard-meta { font-size: 11px; color: #94a3b8; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .vcard-btns { display: flex; flex-wrap: wrap; gap: 5px; margin-top: auto; }
  .swatch { width: 12px; height: 12px; border-radius: 999px; display: inline-block; border: 1px solid rgba(255,255,255,.4); }

  /* Modals, 3D Viewer, Code Inspector & Overview */
  .toast { position: fixed; bottom: 20px; right: 20px; background: #1e293b; border: 1px solid var(--accent); color: #fff; padding: 10px 16px; border-radius: 10px; font-size: 13px; display: none; z-index: 200; box-shadow: 0 10px 30px rgba(0,0,0,.45); }
  dialog { background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: 14px; padding: 18px 20px; max-width: 680px; width: 95%; }
  dialog::backdrop { background: rgba(0,0,0,.74); }
  .form-row { margin-bottom: 12px; }
  .form-row label { display: block; font-size: 12px; color: var(--muted); margin-bottom: 4px; }
  .form-row input { width: 100%; }
  .m3d-layout { display: grid; grid-template-columns: 1fr 275px; gap: 14px; align-items: start; }
  @media (max-width: 820px) { .m3d-layout { grid-template-columns: 1fr; } }
  .m3d-canvas-wrap { position: relative; background: radial-gradient(circle at 50% 35%, #1d2b4e 0%, #090e1d 100%); border: 1px solid var(--border); border-radius: 12px; overflow: hidden; }
  #glCanvas { width: 100%; height: 430px; display: block; cursor: grab; }
  #glCanvas:active { cursor: grabbing; }
  .m3d-overlay { position: absolute; left: 10px; bottom: 8px; font-size: 11px; color: rgba(226,232,240,.75); pointer-events: none; background: rgba(11,16,32,.65); padding: 3px 8px; border-radius: 6px; }
  .m3d-side { display: flex; flex-direction: column; gap: 9px; max-height: 465px; overflow: auto; }
  .m3d-box { background: var(--panel2); border: 1px solid var(--border); border-radius: 10px; padding: 9px 10px; font-size: 12px; }
  .m3d-box h4 { margin: 0 0 6px; font-size: 12px; color: var(--accent); }
  .bone-list { max-height: 150px; overflow: auto; display: flex; flex-direction: column; gap: 3px; }
  .bone-item { display: flex; align-items: center; gap: 6px; font-family: ui-monospace, Consolas, monospace; font-size: 11.5px; cursor: pointer; }
  .bone-item.vis-highlight { color: #fcd34d; font-weight: 700; }
  pre.code-out { background: #070b16; border: 1px solid var(--border); border-radius: 8px; padding: 10px; max-height: 300px; overflow: auto; font-size: 11.5px; color: #cbd5e1; white-space: pre-wrap; margin: 0; font-family: ui-monospace, Consolas, monospace; }
  .code-viewer { background: #070b16; border: 1px solid var(--border); border-radius: 8px; max-height: 440px; overflow: auto; font-family: ui-monospace, Consolas, monospace; font-size: 12px; line-height: 1.5; }
  .cv-line { display: flex; padding: 0 10px; white-space: pre; }
  .cv-line.hl { background: rgba(239,68,68,.24); border-left: 3px solid var(--fail); }
  .cv-ln { color: #64748b; width: 48px; flex: 0 0 48px; text-align: right; padding-right: 12px; user-select: none; }
  .ov-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 11px; max-height: 460px; overflow: auto; }
  .ov-card { background: var(--panel2); border: 1px solid var(--border); border-radius: 10px; padding: 11px 13px; cursor: pointer; transition: .15s; }
  .ov-card:hover { border-color: var(--accent); }
  /* UI & Screens Viewer */
  .ui-sec-title { font-size: 14px; font-weight: 700; margin: 14px 0 9px; display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .ui-screen-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 12px; margin-bottom: 16px; }
  .ui-card { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 11px 13px; display: flex; flex-direction: column; gap: 8px; }
  .ui-card:hover { border-color: var(--accent); }
  .ui-thumb-wrap { height: 130px; background: repeating-conic-gradient(#0f172a 0% 25%, #162039 0% 50%) 50% / 16px 16px; border: 1px solid var(--border); border-radius: 8px; display: flex; align-items: center; justify-content: center; overflow: hidden; cursor: pointer; }
  .ui-thumb { max-width: 100%; max-height: 100%; image-rendering: pixelated; object-fit: contain; }
  .ui-stage-wrap { background: repeating-conic-gradient(#0b1224 0% 25%, #141e36 0% 50%) 50% / 16px 16px; border: 1px solid var(--border); border-radius: 12px; padding: 16px; overflow: auto; max-height: 460px; display: flex; align-items: center; justify-content: center; }
  .ui-stage { position: relative; display: inline-block; line-height: 0; }
  .ui-stage img { image-rendering: pixelated; display: block; }
  .ui-slot-box { position: absolute; border: 1px solid rgba(250,204,21,.9); background: rgba(250,204,21,.16); box-sizing: border-box; pointer-events: none; }
  .ui-sprite-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(155px, 1fr)); gap: 9px; }
  .ui-sprite-card { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 8px; text-align: center; cursor: pointer; display: flex; flex-direction: column; gap: 5px; }
  .ui-sprite-card:hover { border-color: var(--accent); }
  .ui-sprite-box { height: 76px; background: #0b1224; border-radius: 6px; display: flex; align-items: center; justify-content: center; overflow: hidden; padding: 4px; }
  .book-panel { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 12px 14px; margin-bottom: 16px; }
  /* Clean V6.0 Header Tools Menu & Sub-Filters */
  .tools-menu { position: relative; display: inline-block; }
  .tools-menu summary { list-style: none; background: var(--panel2); border: 1px solid var(--border); border-radius: 8px; padding: 6.5px 10px; font-size: 12.5px; font-weight: 600; cursor: pointer; user-select: none; }
  .tools-menu summary::-webkit-details-marker { display: none; }
  .tools-menu summary:hover { border-color: var(--accent); background: #223059; }
  .tools-pop { position: absolute; right: 0; top: calc(100% + 6px); background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 10px; min-width: 245px; display: flex; flex-direction: column; gap: 7px; z-index: 60; box-shadow: 0 12px 30px rgba(0,0,0,.55); }
  .sub-pills { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
  .sub-pill { padding: 4.5px 10px; border-radius: 999px; font-size: 12px; background: var(--panel); border: 1px solid var(--border); color: var(--muted); cursor: pointer; display: inline-flex; align-items: center; gap: 5px; }
  .sub-pill:hover { border-color: var(--accent); color: var(--text); }
  .sub-pill.active { background: #1e3a5f; border-color: var(--accent); color: #fff; font-weight: 700; }
  .cov-chip.clickable { cursor: pointer; transition: .15s; }
  .cov-chip.clickable:hover { border-color: var(--accent); transform: translateY(-1px); }
  .hint-banner { background: rgba(56,189,248,.09); border: 1px solid rgba(56,189,248,.28); border-radius: 10px; padding: 8px 12px; font-size: 12px; color: #bae6fd; margin-bottom: 10px; display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  /* V7.0 9-Pillar Systems Matrix, Mob Deep Profile & Text Book Reader */
  .pillars-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 12px 14px; margin-bottom: 12px; }
  .pillars-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 10px; flex-wrap: wrap; }
  .pillars-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 9px; }
  .pillar-card { background: var(--panel2); border: 1px solid var(--border); border-radius: 10px; padding: 9px 11px; display: flex; flex-direction: column; gap: 6px; }
  .pillar-card.p-ok { border-color: rgba(34,197,94,.4); }
  .pillar-card.p-mid { border-color: rgba(245,158,11,.42); }
  .pillar-card.p-low { border-color: rgba(239,68,68,.42); }
  .pillar-top { display: flex; justify-content: space-between; align-items: center; gap: 6px; font-size: 12.5px; }
  .pillar-det { font-size: 11px; color: var(--muted); }
  .pillar-miss { font-size: 11px; color: #fca5a5; font-family: ui-monospace, Consolas, monospace; word-break: break-word; }
  .prof-chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
  .prof-chip { font-size: 11.5px; padding: 3px 9px; border-radius: 999px; border: 1px solid var(--border); background: var(--panel2); color: var(--muted); }
  .prof-chip.on { border-color: rgba(34,197,94,.55); background: rgba(34,197,94,.14); color: #86efac; font-weight: 600; }
  .prof-sec { background: var(--panel2); border: 1px solid var(--border); border-radius: 10px; padding: 9px 11px; margin-bottom: 8px; }
  .prof-sec h4 { margin: 0 0 6px; font-size: 12px; color: var(--accent); }
  .prof-tags { display: flex; flex-wrap: wrap; gap: 5px; }
  .prof-tag { font-size: 11px; padding: 2px 7px; border-radius: 6px; background: rgba(15,23,42,.85); border: 1px solid var(--border); font-family: ui-monospace, Consolas, monospace; color: #cbd5e1; }
  .prof-tag.clickable { cursor: pointer; color: #7dd3fc; }
  .prof-tag.clickable:hover { border-color: var(--accent); }
  .tbook-body { background: #091022; border: 1px solid var(--border); border-radius: 10px; padding: 13px 15px; max-height: 290px; overflow: auto; white-space: pre-wrap; line-height: 1.6; font-size: 13px; color: #dbeafe; }
  .tbook-recipes { margin-top: 8px; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; font-size: 11.5px; color: var(--muted); }
  /* V9.0 Snapshot Diff Strip, Live In-Game Capture Panel & Localization Table */
  .snap-strip { margin-top: 9px; padding: 7px 11px; border-radius: 9px; background: rgba(15,23,42,.75); border: 1px solid rgba(56,189,248,.32); display: none; flex-wrap: wrap; gap: 7px; align-items: center; font-size: 11.5px; }
  .d-pos { color: #86efac; background: rgba(34,197,94,.14); border: 1px solid rgba(34,197,94,.42); padding: 2px 7px; border-radius: 6px; font-weight: 700; }
  .d-neg { color: #fca5a5; background: rgba(239,68,68,.15); border: 1px solid rgba(239,68,68,.42); padding: 2px 7px; border-radius: 6px; font-weight: 700; }
  .d-neu { color: #cbd5e1; background: rgba(100,116,139,.18); border: 1px solid var(--border); padding: 2px 7px; border-radius: 6px; }
  .live-cap-wrap { margin-top: 10px; background: #091022; border: 1px solid var(--border); border-radius: 10px; padding: 9px 11px; display: none; }
  .live-cap-img { width: 100%; max-height: 310px; object-fit: contain; border-radius: 8px; border: 1px solid var(--border); background: #020617; cursor: zoom-in; display: block; margin-top: 7px; }
  .vi-table { width: 100%; border-collapse: collapse; font-size: 12px; }
  .vi-table th, .vi-table td { padding: 6px 8px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: top; }
  .vi-table th { position: sticky; top: 0; background: var(--panel2); color: var(--muted); font-size: 11px; }
</style>
</head>
<body>
<header>
  <div class="brand">
    <span>🦖 Horizon Mod Port Studio</span>
    <span class="tag">V9.0 LIVE GAME · PACK GEN · SNAPSHOT</span>
  </div>
  <div class="controls">
    <select id="modSelect"></select>
    <button id="btnScan" class="primary" onclick="runScan()">🔄 Quét lại</button>
    <button onclick="openAllModsOverview()">📊 So sánh Mod</button>
    <button class="good" onclick="openAutofixModal()">🔧 Auto-Fix</button>
    <button id="btnCopy" onclick="copyPrompt()">📋 Copy lỗi AI</button>
    <details class="tools-menu" id="toolsMenu">
      <summary>⚙️ Công cụ khác ▾</summary>
      <div class="tools-pop">
        <div style="font-size:11px;color:var(--muted)">Đường dẫn .jar / folder Java tùy chỉnh:</div>
        <input id="javaOverride" type="text" placeholder="Để trống = tự nhận trong .local" style="width:100%">
        <button id="btnSelfTest" onclick="document.getElementById('toolsMenu').open=false;runSelfTest()">🧪 Chạy Self-Test (51 bài)</button>
        <button onclick="document.getElementById('toolsMenu').open=false;openViWorkbench()">🇻🇳 Trạm Việt hóa (vi_vn.json)</button>
        <button onclick="document.getElementById('toolsMenu').open=false;document.getElementById('rustDlg').showModal()">⚙ Cargo Check / Test Rust</button>
        <button onclick="document.getElementById('toolsMenu').open=false;document.getElementById('scaffoldDlg').showModal()">⚡ Tạo khung Mod 26.3 mới</button>
      </div>
    </details>
  </div>
</header>

<main>
  <div class="kpis" style="grid-template-columns:repeat(auto-fit,minmax(200px,1fr))">
    <div class="kpi"><div class="label">Tiến độ hoàn thiện</div><div class="val" id="kpiScore" style="color:var(--pass)">—</div><div class="sub" id="kpiTime">Chưa quét</div></div>
    <div class="kpi" style="cursor:pointer" onclick="setTab('overview')" title="Bấm để xem danh sách lỗi cần sửa"><div class="label">🔴 Lỗi cần sửa ngay</div><div class="val" id="kpiFail" style="color:var(--fail)">—</div><div class="sub">Thiếu nội dung / sai ảnh / sai thông số</div></div>
    <div class="kpi"><div class="label">🟡 Cảnh báo nên xem</div><div class="val" id="kpiWarn" style="color:var(--warn)">—</div><div class="sub">Lệch nhỏ / physics / biến thể phụ</div></div>
    <div class="kpi" style="cursor:pointer" onclick="setTab('logic')" title="Bấm để xem chi tiết class hành vi Java"><div class="label">🧠 Logic &amp; Quy mô Java</div><div class="val" id="kpiBehavior" style="color:var(--accent)">—</div><div class="sub" id="kpiBehaviorSub">Chưa đối chiếu</div></div>
  </div>

  <div class="bar-wrap">
    <div class="bar-head">
      <strong id="barTitle">Chọn mod và bấm Quét lại</strong>
      <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">
        <span id="barPct" style="color:var(--muted)"></span>
        <button class="mini" onclick="saveProgressSnapshot()" title="Lưu ảnh chụp tiến độ hiện tại vào .local/studio-snapshots/ để so sánh Trước ↔ Sau">📌 Lưu mốc tiến độ</button>
      </div>
    </div>
    <div class="bar"><div class="bar-pass" id="barPass" style="width:0%"></div></div>
    <div class="cov-strip" id="covStrip"></div>
    <div class="snap-strip" id="snapStrip"></div>
  </div>

  <div class="tabs" id="tabs"></div>

  <!-- Audit / To-Do / Logic / Full Log View -->
  <div id="auditSection">
    <div id="pillarsPanel" class="pillars-wrap" style="display:none"></div>
    <div class="sub-pills" id="subPills"></div>
    <div class="toolbar">
      <input id="searchBox" type="text" placeholder="Tìm nhanh tên mob, đồ, block, lỗi..." oninput="renderTable()">
      <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap">
        <button class="mini" onclick="copyCategoryBrief()">🤖 Copy lệnh gửi AI sửa mục đang xem</button>
        <label id="onlyIssuesWrap" style="font-size:12.5px;color:var(--muted);display:flex;align-items:center;gap:6px;cursor:pointer">
          <input type="checkbox" id="onlyIssues" onchange="renderTable()"> Chỉ hiện Đỏ &amp; Vàng
        </label>
      </div>
    </div>
    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th style="width:92px">Mức độ</th>
            <th style="width:118px">Mục</th>
            <th style="width:36%">Nội dung kiểm tra</th>
            <th style="width:21%">Chuẩn bản Java</th>
            <th style="width:21%">Hiện tại (Rust / JSON)</th>
          </tr>
        </thead>
        <tbody id="tbody">
          <tr><td colspan="5" class="empty">Đang tải danh sách mod...</td></tr>
        </tbody>
      </table>
    </div>
  </div>

  <!-- Visual Catalog & Batch Port Workbench View -->
  <div id="catalogSection" style="display:none">
    <div class="hint-banner">
      <span>💡 <strong>Mẹo nhanh:</strong> Bấm <b>🎲 3D</b> để xem mô hình (có nút chuyển <b>Con lớn / Con non</b>) · Bấm <b>⚡ Port</b> để tự tạo file JSON &amp; ảnh vào <code>horizon-mods/</code> · Bấm <b>🤖 Brief</b> để copy lệnh cho AI code logic Rust.</span>
      <span id="omeletStatus" style="font-size:11.5px;color:#fcd34d"></span>
    </div>
    <div class="cat-bar">
      <div class="cat-pills" id="catSubTabs"></div>
      <div style="display:flex;gap:7px;align-items:center;flex-wrap:wrap">
        <select id="catPortFilter" onchange="renderCatalog()">
          <option value="all">Tất cả (Đã port + Chưa port)</option>
          <option value="missing">⬜ Chỉ hiện chưa port</option>
          <option value="ported">✅ Chỉ hiện đã port</option>
        </select>
        <input id="catSearch" type="text" placeholder="Tìm mob, block, item, sound..." oninput="renderCatalog()" style="width:210px">
      </div>
    </div>
    <div class="batch-bar" id="batchBar">
      <div>
        <strong id="batchCountLbl">Đã chọn: 0 mục</strong>
        <span style="color:var(--muted);margin-left:8px">(Tick các mục chưa port để tự động tạo hàng loạt JSON + Assets 1 lần)</span>
      </div>
      <div style="display:flex;gap:6px;flex-wrap:wrap">
        <button class="mini" onclick="batchSelectVisibleMissing()">☑ Chọn mục chưa port đang hiện</button>
        <button class="mini" onclick="batchClear()">✕ Bỏ chọn</button>
        <button class="mini" id="batchBriefBarBtn" onclick="copyBatchBriefNow()" disabled>🤖 Copy Batch Brief</button>
        <button class="mini good" id="batchPortBtn" onclick="openBatchPortModal()" disabled>⚡ Port hàng loạt (0)</button>
      </div>
    </div>
    <div id="catStatus" style="font-size:12px;color:var(--muted);margin-bottom:9px"></div>
    <div class="cat-grid" id="catGrid"></div>
  </div>

  <!-- UI & Screens Visual Gallery View -->
  <div id="uiSection" style="display:none">
    <div id="uiSummaryBar" class="cat-bar">
      <div id="uiCountsLbl" style="font-size:13px;font-weight:700">Đang tải danh sách UI &amp; Screens...</div>
      <div style="display:flex;gap:7px;align-items:center;flex-wrap:wrap">
        <select id="uiGroupSel" onchange="renderUiSprites()"></select>
        <input id="uiSearch" type="text" placeholder="Tìm màn hình, nút, sprite GUI..." oninput="renderUiSprites()" style="width:220px">
      </div>
    </div>
    <div class="ui-sec-title"><span>🖥️ Màn hình &amp; Container Screens của Mod</span></div>
    <div id="uiScreenGrid" class="ui-screen-grid"></div>
    <div id="uiBookPanel" class="book-panel" style="display:none">
      <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:10px;flex-wrap:wrap">
        <strong id="bookTitle">📖 Xem lật trang Guidebook / Sách</strong>
        <div style="display:flex;gap:6px;align-items:center">
          <button class="mini" onclick="bookStep(-1)">◀ Trang trước</button>
          <span id="bookPageLbl" style="font-size:12px;color:var(--muted)">1 / 1</span>
          <button class="mini primary" onclick="bookStep(1)">Trang sau ▶</button>
        </div>
      </div>
      <div class="ui-stage-wrap" style="max-height:340px">
        <img id="bookImg" class="pixel-icon" style="max-height:300px;max-width:100%;image-rendering:pixelated">
      </div>
    </div>
    <div id="uiTextBookPanel" class="book-panel" style="display:none">
      <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:10px;flex-wrap:wrap">
        <strong id="tbookTitle">📚 Từ điển / Sách hướng dẫn chữ (JSON+TXT)</strong>
        <div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap">
          <select id="tbSel" onchange="selectTextBook(Number(this.value))" style="max-width:260px"></select>
          <button class="mini" onclick="textBookStep(-1)">◀ Trước</button>
          <span id="tbPageLbl" style="font-size:12px;color:var(--muted)">1 / 1</span>
          <button class="mini primary" onclick="textBookStep(1)">Sau ▶</button>
          <button id="tb3dBtn" class="mini good" style="display:none" onclick="openTextBookEntity3d()">🎲 Xem 3D Mob này</button>
        </div>
      </div>
      <div id="tbBody" class="tbook-body"></div>
      <div id="tbRecipes" class="tbook-recipes" style="display:none"></div>
    </div>
    <div class="ui-sec-title"><span>🖼️ Toàn bộ GUI Textures &amp; Sprites (`textures/gui/`, `hud/`, `abilities/`, `slot/`)</span><span id="uiSpriteCount" style="font-size:12px;color:var(--muted)"></span></div>
    <div id="uiSpriteGrid" class="ui-sprite-grid"></div>
  </div>
</main>

<!-- Interactive GUI Screen / Sprite Previewer Modal -->
<dialog id="uiDlg" style="max-width:940px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:10px;flex-wrap:wrap">
    <div>
      <strong id="uiDlgTitle" style="font-size:15px">🖥️ Xem giao diện UI</strong>
      <span id="uiDlgMeta" class="badge b-info" style="margin-left:8px"></span>
    </div>
    <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center">
      <button class="mini" onclick="setUiZoom(1)">1×</button>
      <button class="mini primary" onclick="setUiZoom(2)">2×</button>
      <button class="mini" onclick="setUiZoom(3)">3×</button>
      <button class="mini" onclick="setUiZoom(4)">4×</button>
      <label id="uiSlotToggleWrap" style="font-size:12px;color:#fcd34d;display:none;align-items:center;gap:4px;cursor:pointer;margin-left:4px">
        <input type="checkbox" id="uiShowSlots" checked onchange="renderUiStage()"> Khung Slot (18×18)
      </label>
      <button id="uiJavaBtn" class="mini" style="display:none" onclick="openUiJava()">📄 Xem Java</button>
      <button class="mini" onclick="document.getElementById('uiDlg').close()">✕ Đóng</button>
    </div>
  </div>
  <div class="ui-stage-wrap">
    <div class="ui-stage" id="uiStage"></div>
  </div>
  <div id="uiTexStrip" style="display:flex;gap:7px;overflow:auto;margin-top:10px;padding-bottom:4px"></div>
</dialog>

<!-- V7.0 Deep Per-Mob Entity Profile Modal -->
<dialog id="mobProfileDlg" style="max-width:740px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:10px;flex-wrap:wrap">
    <div>
      <strong id="mpTitle" style="font-size:15px">🧬 Hồ sơ chi tiết Mob</strong>
      <span id="mpClass" class="badge b-info" style="margin-left:8px"></span>
    </div>
    <div style="display:flex;gap:6px;flex-wrap:wrap">
      <button id="mp3dBtn" class="mini primary" style="display:none" onclick="openMobProfile3d()">🎲 Xem 3D</button>
      <button id="mpLiveBtn" class="mini" onclick="openMobProfileLiveCapture()">🎮 Chụp in-game</button>
      <button id="mpJavaBtn" class="mini" style="display:none" onclick="openMobProfileJava()">📄 Xem Java</button>
      <button id="mpAiBriefBtn" class="mini primary" style="display:none" onclick="copyMobAiBrief()">🤖 Copy AI Parity Brief</button>
      <button id="mpBriefBtn" class="mini good" onclick="copyMobProfileBrief()">🤖 Copy Mob Brief</button>
      <button class="mini" onclick="document.getElementById('mobProfileDlg').close()">✕ Đóng</button>
    </div>
  </div>
  <div id="mpBody"></div>
</dialog>

<!-- V8.0/V9.5 Mixin Injection Map, Event Hooks, Config Keys & Shader/VFX Inspector Modal -->
<dialog id="hooksDlg" style="max-width:900px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:10px;flex-wrap:wrap">
    <strong id="hkTitle" style="font-size:15px">⚡ Bản đồ Mixin, Event Hooks, Config &amp; Shader/VFX Java</strong>
    <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center">
      <button id="hkTabVfx" class="mini" onclick="renderHooksModal('vfx')">✨ Shader &amp; VFX</button>
      <button id="hkTabMix" class="mini primary" onclick="renderHooksModal('mixins')">🧩 Mixins</button>
      <button id="hkTabEv" class="mini" onclick="renderHooksModal('events')">⚡ Event Hooks</button>
      <button id="hkTabCfg" class="mini" onclick="renderHooksModal('config')">⚙️ Config Keys</button>
      <input id="hkSearch" type="text" placeholder="Lọc class, shader, target..." oninput="renderHooksModal(HOOKS_TAB)" style="width:180px">
      <button class="mini" onclick="document.getElementById('hooksDlg').close()">✕ Đóng</button>
    </div>
  </div>
  <div id="hkSummary" style="font-size:12px;color:var(--muted);margin-bottom:8px"></div>
  <div id="hkBody" style="max-height:430px;overflow:auto;display:flex;flex-direction:column;gap:7px"></div>
</dialog>

<!-- Multi-Texture WebGL1 3D Model + Block + Live Animation + Hitbox Viewer Modal -->
<dialog id="model3dDlg" style="max-width:980px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:10px;flex-wrap:wrap">
    <div>
      <strong id="m3dTitle" style="font-size:15px">🎲 3D Viewer</strong>
      <span id="m3dBadge" class="badge b-info" style="margin-left:8px"></span>
    </div>
    <div style="display:flex;gap:6px;flex-wrap:wrap">
      <button id="m3dLiveBtn" class="mini primary" onclick="captureLiveInGame()" title="Khởi chạy Horizon offscreen trong thư mục tạm cách ly (không đụng saves/), spawn mục này và chụp ảnh PNG thật">🎮 Chụp trong game thật</button>
      <button id="m3dCopyRustBtn" class="mini good" style="display:none" onclick="copyModel3dRust()">🦀 Copy Rust Model Code</button>
      <button class="mini" onclick="m3dResetCam()">🎯 Reset góc nhìn</button>
      <button class="mini" onclick="closeModel3d()">✕ Đóng</button>
    </div>
  </div>
  <div class="m3d-layout">
    <div class="m3d-canvas-wrap">
      <canvas id="glCanvas" width="660" height="430"></canvas>
      <div class="m3d-overlay">Kéo chuột xoay 360° • Cuộn chuột zoom • Lưới 16×16 = 1 Block • 0% CPU khi đóng</div>
    </div>
    <div class="m3d-side">
      <div class="m3d-box" id="m3dVarBox" style="display:none">
        <h4 id="m3dVarTitle">🧬 Dạng Model / Biến thể</h4>
        <select id="m3dVarSel" style="width:100%" onchange="m3dSwitchVariant(this.value)"></select>
      </div>
      <div class="m3d-box" id="m3dTexBox" style="display:none">
        <h4>🖼️ Texture biến thể</h4>
        <select id="m3dTexSel" style="width:100%" onchange="m3dLoadPrimaryTexture(this.value)"></select>
      </div>
      <div class="m3d-box" id="m3dAnimBox">
        <h4>🎬 Animation &amp; Hiển thị</h4>
        <select id="m3dAnimSel" style="width:100%;margin-bottom:6px" onchange="m3dSelectAnim(this.value)"></select>
        <div id="m3dPlayerAnimRow" style="display:none;margin-bottom:6px">
          <div style="font-size:11px;color:#93c5fd;margin-bottom:3px">🏃 Animation Player đi kèm (kết hợp)</div>
          <select id="m3dPlayerAnimSel" style="width:100%" onchange="m3dSelectPlayerAnim(this.value)"></select>
        </div>
        <div style="display:flex;gap:6px;align-items:center;margin-bottom:5px">
          <button class="mini primary" id="m3dPlayBtn" onclick="m3dTogglePlay()">⏸ Dừng</button>
          <span id="m3dTimeLbl" style="font-family:monospace;font-size:11px;color:var(--muted)">0.00s</span>
        </div>
        <input id="m3dScrub" type="range" min="0" max="100" value="0" style="width:100%" oninput="m3dScrubTo(this.value)">
        <div style="display:flex;flex-wrap:wrap;gap:9px;margin-top:6px;color:var(--muted);font-size:11.5px">
          <label style="display:flex;align-items:center;gap:4px;cursor:pointer"><input type="checkbox" id="m3dAutoRot" checked> Tự xoay</label>
          <label style="display:flex;align-items:center;gap:4px;cursor:pointer"><input type="checkbox" id="m3dShowGrid" checked> Lưới 1 block</label>
          <label style="display:flex;align-items:center;gap:4px;cursor:pointer" id="m3dHitboxWrap"><input type="checkbox" id="m3dShowHitbox"> Hitbox Java</label>
          <label style="display:none;align-items:center;gap:4px;cursor:pointer;color:#fcd34d" id="m3dEquipWrap"><input type="checkbox" id="m3dShowEquip" onchange="m3dToggleDefaultEquip(this.checked)"> Trang bị / yên (★)</label>
          <label style="display:none;align-items:center;gap:4px;cursor:pointer;color:#93c5fd" id="m3dPlayerWrap"><input type="checkbox" id="m3dShowPlayer"> 🧍 Xem trên Player 3D</label>
        </div>
      </div>
      <div class="m3d-box">
        <h4>🦴 Xương / Elements (<span id="m3dBoneCount">0</span>)</h4>
        <div style="font-size:11px;color:var(--muted);margin-bottom:4px">Màu vàng ★ = bone ẩn/hiện theo trạng thái Java</div>
        <div class="bone-list" id="m3dBoneList"></div>
      </div>
    </div>
  </div>
  <div id="m3dLiveBox" class="live-cap-wrap">
    <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">
      <strong id="m3dLiveTitle" style="font-size:12.5px;color:#7dd3fc">🎮 Ảnh chụp trong Horizon Engine thật (so sánh với Java 3D ở trên)</strong>
      <span id="m3dLiveMeta" style="font-size:11.5px;color:var(--muted)"></span>
    </div>
    <div id="m3dLiveStatus" style="font-size:12px;color:var(--muted);margin-top:4px"></div>
    <img id="m3dLiveImg" class="live-cap-img" style="display:none" onclick="window.open(this.src,'_blank')" title="Bấm để mở ảnh kích thước đầy đủ">
  </div>
</dialog>

<!-- V9.0 1-Click vi_vn.json Localization Workbench Modal -->
<dialog id="viDlg" style="max-width:840px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:10px;flex-wrap:wrap">
    <div>
      <strong id="viTitle" style="font-size:15px">🇻🇳 Trạm Việt hóa (`vi_vn.json`)</strong>
      <span id="viBadge" class="badge b-info" style="margin-left:8px"></span>
    </div>
    <div style="display:flex;gap:6px;flex-wrap:wrap">
      <button id="viSyncJavaBtn" class="mini primary" style="display:none" onclick="syncJavaViFromModal()">⚡ Đồng bộ từ Java vi_vn.json</button>
      <button id="viCopyBriefBtn" class="mini good" onclick="copyViBrief()">🤖 Copy Brief Việt hóa</button>
      <button class="mini" onclick="document.getElementById('viDlg').close()">✕ Đóng</button>
    </div>
  </div>
  <div id="viStatus" style="font-size:12px;color:var(--muted);margin-bottom:8px">Đang phân tích en_us.json ↔ vi_vn.json...</div>
  <input id="viSearch" type="text" placeholder="Lọc key hoặc chữ tiếng Anh còn thiếu..." oninput="renderViTable()" style="width:100%;margin-bottom:8px">
  <div style="max-height:380px;overflow:auto;border:1px solid var(--border);border-radius:10px">
    <table class="vi-table">
      <thead><tr><th style="width:38%">Key dịch</th><th style="width:36%">Tiếng Anh (`en_us.json`)</th><th style="width:26%">Có sẵn ở Java `vi_vn`</th></tr></thead>
      <tbody id="viTbody"><tr><td colspan="3" class="empty">Đang tải...</td></tr></tbody>
    </table>
  </div>
</dialog>

<!-- Inline Rust / Java Code Inspector Modal -->
<dialog id="codeDlg" style="max-width:860px">
  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:8px">
    <strong id="codeTitle" style="font-size:14px">📄 Code Inspector</strong>
    <div style="display:flex;gap:6px">
      <button class="mini" onclick="copyCodeViewer()">📋 Copy Code</button>
      <button class="mini" onclick="document.getElementById('codeDlg').close()">✕ Đóng</button>
    </div>
  </div>
  <div id="codeMeta" style="font-size:11.5px;color:var(--muted);margin-bottom:7px"></div>
  <div id="codeBody" class="code-viewer"></div>
</dialog>

<!-- All Mods Overview Modal -->
<dialog id="allModsDlg" style="max-width:900px">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
    <h3 style="margin:0">📊 Tổng quan tiến độ tất cả Mod trong Workspace</h3>
    <button class="mini" onclick="document.getElementById('allModsDlg').close()">✕ Đóng</button>
  </div>
  <div id="ovStatus" style="font-size:12px;color:var(--muted);margin-bottom:10px">Đang quét nhanh tất cả các mod...</div>
  <div id="ovGrid" class="ov-grid"></div>
</dialog>

<!-- Safe 1-Click Auto-Fix Modal -->
<dialog id="autofixDlg" style="max-width:740px">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
    <h3 style="margin:0">🔧 Auto-Fix 1-Click (Có Dry-Run xem trước an toàn)</h3>
    <button class="mini" onclick="document.getElementById('autofixDlg').close()">✕ Đóng</button>
  </div>
  <p style="font-size:12.5px;color:var(--muted);margin-top:0">Chỉ sửa các lỗi JSON / tài nguyên có đáp án chính xác 100% từ Java. Luôn xem trước danh sách thay đổi trước khi áp dụng.</p>
  <div id="afActions" style="display:flex;flex-wrap:wrap;gap:6px;margin-bottom:10px"></div>
  <div id="afStatus" style="font-size:12.5px;font-weight:700;margin-bottom:6px;color:var(--accent)">Chọn 1 tác vụ bên trên.</div>
  <pre id="afLog" class="code-out" style="min-height:130px">(Chưa chạy)</pre>
  <div style="display:flex;gap:8px;justify-content:flex-end;margin-top:10px">
    <button id="afApplyBtn" class="good" style="display:none" onclick="applyAutofixNow()">⚡ Áp dụng sửa ngay &amp; Quét lại</button>
  </div>
</dialog>

<!-- Single & Batch Port Workbench Modal -->
<dialog id="portDlg" style="max-width:790px">
  <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
    <h3 id="portTitle" style="margin:0">⚡ Port nhanh nội dung</h3>
    <button class="mini" onclick="document.getElementById('portDlg').close()">✕ Đóng</button>
  </div>
  <div id="portStatus" style="font-size:12.5px;margin-bottom:8px;color:var(--accent)">Đang tính toán danh sách file...</div>
  <pre id="portFiles" class="code-out" style="max-height:180px;margin-bottom:10px"></pre>
  <div id="portRustWrap" style="display:none">
    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:5px">
      <strong style="font-size:12.5px;color:#86efac">🦀 Rust Pack Blueprint (species + AI Goals map 1:1 + 3D Model + Animation):</strong>
      <button class="mini" onclick="copyPortRust()">📋 Copy Rust Pack</button>
    </div>
    <pre id="portRust" class="code-out" style="max-height:190px"></pre>
  </div>
  <div style="display:flex;gap:8px;justify-content:flex-end;margin-top:12px;flex-wrap:wrap">
    <button id="portBriefBtn" onclick="copyPortBrief()">🤖 Copy AI Port Brief (Java + Rust)</button>
    <button id="portApplyBtn" class="good" onclick="applyPortNow()">⚡ Tạo &amp; Copy toàn bộ JSON + Assets ngay</button>
  </div>
</dialog>

<!-- Scaffold Modal -->
<dialog id="scaffoldDlg">
  <h3 style="margin-top:0">⚡ Tạo khung Mod 26.3 (từ .jar hoặc source .java)</h3>
  <div class="form-row"><label>Đường dẫn file .jar hoặc thư mục source Java:</label><input id="scJava" type="text" placeholder="C:\path\to\mod.jar"></div>
  <div class="form-row"><label>Mod ID (vd: ice_and_fire):</label><input id="scId" type="text" placeholder="my_new_mod"></div>
  <div class="form-row"><label>Thư mục xuất (mặc định: horizon-mods/&lt;mod_id&gt;):</label><input id="scOut" type="text" placeholder="horizon-mods/my_new_mod"></div>
  <div class="form-row">
    <label style="display:flex;align-items:center;gap:8px;cursor:pointer;color:var(--text)">
      <input id="scCopyRes" type="checkbox" style="width:auto"> Copy &amp; chuyển đổi sẵn `assets/` + `data/` sang chuẩn 26.3
    </label>
  </div>
  <div id="scResult" style="font-size:12px;color:#86efac;margin-bottom:12px;white-space:pre-wrap"></div>
  <div style="display:flex;gap:8px;justify-content:flex-end">
    <button onclick="document.getElementById('scaffoldDlg').close()">Đóng</button>
    <button class="good" onclick="runScaffold()">Tạo khung ngay</button>
  </div>
</dialog>

<!-- Self-Test Modal -->
<dialog id="selfTestDlg" style="max-width:720px">
  <h3 style="margin-top:0">🧪 Kết quả Self-Test v9.0 (51 bài kiểm chứng toàn diện)</h3>
  <div id="stSummary" style="font-weight:700;margin-bottom:10px">Đang chạy...</div>
  <div id="stList" style="max-height:390px;overflow:auto;font-size:12px;line-height:1.55"></div>
  <div style="display:flex;justify-content:flex-end;margin-top:14px">
    <button onclick="document.getElementById('selfTestDlg').close()">Đóng</button>
  </div>
</dialog>

<!-- Cargo Runner Modal -->
<dialog id="rustDlg" style="max-width:740px">
  <h3 style="margin-top:0">⚙ Chạy nhanh Rust Check / Unit Tests</h3>
  <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:12px">
    <button class="primary" onclick="runRust('check_client')">▶ cargo check -p horizon-client</button>
    <button onclick="runRust('test_species')">▶ test mobs::species</button>
    <button onclick="runRust('test_armor')">▶ test mobs::armor</button>
  </div>
  <div id="rustStatus" style="font-size:12px;color:var(--muted);margin-bottom:6px">Chọn lệnh để chạy.</div>
  <pre id="rustOut" class="code-out" style="max-height:340px"></pre>
  <div style="display:flex;justify-content:flex-end;margin-top:12px">
    <button onclick="document.getElementById('rustDlg').close()">Đóng</button>
  </div>
</dialog>

<audio id="sharedAudio" preload="none"></audio>
<div id="toast" class="toast"></div>

<script>
let REPORT = null;
let CATALOG = null;
let UI_DATA = null;
let UI_MODAL_CUR = null;
let UI_ZOOM = 2;
let BOOK_IDX = 0;
let TEXT_BOOK_IDX = 0;
let MOB_PROF_CUR = null;
let HOOKS_TAB = 'mixins';
let ACTIVE_TAB = 'overview';
let AUDIT_SUB = 'all';
let CAT_SUB = 'entities';
let CURRENT_AF_ACTION = null;
let CURRENT_PORT = null;
let BATCH_SEL = new Map(); // key "kind:id" -> {kind, id}
let LAST_CODE_TEXT = '';
let VI_DATA = null;
let PARTICLE_TIMERS = [];

// 5 Clean Top-Level Workspace Tabs (replaces 21 cluttered developer tabs!)
const TAB_DEFS = [
  ['overview', '📋 Việc cần làm'],
  ['catalog', '🎨 Kho Nội Dung (3D)'],
  ['ui_screens', '🖥️ Giao diện & Sách'],
  ['logic', '🧠 Logic & Code'],
  ['all', '🔍 Tất cả kiểm tra'],
];

const CAT_VI = {
  render_bones: '🦴 Xương & Render',
  animations: '🎬 Animation',
  timings: '⏱ Thời gian đòn',
  physics: '🧱 Vật lý',
  textures: '🖼️ Ảnh & Model',
  shaders: '✨ Shader & VFX',
  particles: '✨ Hạt (Particle)',
  sounds: '🔊 Âm thanh',
  entities: '🦕 Quái / Mob',
  blocks: '🧱 Block',
  items: '⚔️ Đồ & Vũ khí',
  effects: '🧪 Hiệu ứng',
  data_refs: '📦 Công thức & Loot',
  lang: '🌐 Ngôn ngữ',
  behaviors: '🧠 AI / Hành vi',
  files: '📁 File & JSON',
  code: '🦀 Code Rust',
  mixins: '🧩 Mixin Java',
};

const LOGIC_CATS = new Set(['behaviors', 'code', 'mixins']);

const STATUS_VI = {
  fail: 'Cần sửa',
  warn: 'Nên xem',
  pass: 'Đạt chuẩn',
  info: 'Thông tin',
};

const AF_DEFS = [
  ['fix_item_textures', '🖼️ Sửa PNG Item sai'],
  ['fix_effect_colors', '🧪 Sửa màu Effect'],
  ['fix_missing_effects', '➕ Tạo Effect thiếu'],
  ['fix_entity_stats', '🦕 Đồng bộ Stats Mob'],
  ['fix_missing_lang', '🌐 Bổ sung en_us.json'],
  ['fix_26_3_structure', '📦 Chuẩn hóa 26.3'],
  ['sync_missing_assets', '📁 Đồng bộ Assets/Data thiếu'],
  ['fill_omelet_spawn_eggs', '🍳 Gắn trứng Modded Omelet'],
  ['sync_java_vi_vn', '🇻🇳 Đồng bộ vi_vn từ Java'],
];

function toast(msg) {
  const el = document.getElementById('toast');
  el.textContent = msg;
  el.style.display = 'block';
  clearTimeout(window._tTimer);
  window._tTimer = setTimeout(() => { el.style.display = 'none'; }, 3000);
}
function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, m => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[m]));
}
async function copyText(text, okMsg) {
  try { await navigator.clipboard.writeText(text); toast(okMsg); }
  catch { prompt('Copy nội dung bên dưới:', text); }
}
function playSound(url) {
  if (!url) return;
  const a = document.getElementById('sharedAudio');
  a.pause(); a.src = url;
  a.play().catch(() => toast('Trình duyệt không phát được file .ogg này!'));
}
function clearParticleTimers() {
  for (const t of PARTICLE_TIMERS) clearInterval(t);
  PARTICLE_TIMERS = [];
}

async function init() {
  const res = await fetch('/api/mods');
  const mods = await res.json();
  const sel = document.getElementById('modSelect');
  sel.innerHTML = mods.map(m => `<option value="${esc(m.id)}">${esc(m.display_name)} (${esc(m.id)})${m.java_exists ? ' ✓Java' : ''}</option>`).join('');
  sel.addEventListener('change', () => {
    document.getElementById('javaOverride').value = '';
    CATALOG = null;
    UI_DATA = null;
    BATCH_SEL.clear();
    runScan();
  });
  runScan();
}

async function runScan() {
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  const btn = document.getElementById('btnScan');
  btn.disabled = true; btn.textContent = '⏳ Đang quét...';
  CATALOG = null;
  UI_DATA = null;
  try {
    const q = new URLSearchParams({ mod: modId });
    if (javaOv) q.set('java', javaOv);
    const res = await fetch('/api/scan?' + q.toString());
    const data = await res.json();
    if (modId !== document.getElementById('modSelect').value) return;
    if (data.error) { toast('Lỗi: ' + data.error); return; }
    REPORT = data;
    renderSummary();
    renderTabs();
    if (ACTIVE_TAB === 'catalog') loadAndRenderCatalog();
    else if (ACTIVE_TAB === 'ui_screens') loadAndRenderUi();
    else renderTable();
    toast(`Quét xong ${data.mod.display_name} (${data.score_pct}%) trong ${data.elapsed_sec}s!`);
  } finally {
    btn.disabled = false; btn.textContent = '🔄 Quét lại';
  }
}

function renderSummary() {
  const r = REPORT, c = r.counts;
  const covPct = (r.coverage_pct ?? 100);
  const qualPct = (r.quality_pct ?? r.score_pct);
  document.getElementById('kpiScore').textContent = r.score_pct + '%';
  document.getElementById('kpiScore').style.color = (c.fail === 0 && r.score_pct >= 90) ? 'var(--pass)' : (r.score_pct >= 50 ? 'var(--warn)' : 'var(--fail)');
  const engStr = (r.anim_engines && r.anim_engines.length) ? r.anim_engines.join('+') : 'standard';
  document.getElementById('kpiTime').textContent = `Phủ ${covPct}% × Chuẩn ${qualPct}% • ${c.pass} mục đạt xanh • ${engStr}`;
  document.getElementById('kpiFail').textContent = c.fail;
  document.getElementById('kpiWarn').textContent = c.warn;
  const bt = r.behavior_total || 0, bm = r.behavior_matched || 0;
  document.getElementById('kpiBehavior').textContent = bt ? `${bm}/${bt}` : (r.java_found ? `${r.class_count} class` : '—');
  document.getElementById('kpiBehaviorSub').textContent = r.java_found
    ? `${r.class_count} class · ${r.mixin_count} mixin · quét ${r.elapsed_sec}s`
    : 'Chưa gắn nguồn Java';

  document.getElementById('barTitle').textContent = `${r.mod.display_name} (${r.mod.namespaces.join(', ')}) — ${c.fail === 0 ? '✅ SẠCH LỖI ĐỎ!' : '⚠️ Hoàn thiện ' + r.score_pct + '% · Còn ' + c.fail + ' lỗi cần sửa'}`;
  document.getElementById('barPct').textContent = `Bấm vào từng thẻ bên dưới để nhảy thẳng tới phần tương ứng`;
  const fillColor = (c.fail === 0 && r.score_pct >= 90) ? 'var(--pass)' : (r.score_pct >= 50 ? 'var(--warn)' : 'var(--fail)');
  const barPassEl = document.getElementById('barPass');
  barPassEl.style.background = fillColor;
  barPassEl.style.width = Math.max(0, Math.min(100, r.score_pct)) + '%';

  const chipMap = {
    'Entities': ['catalog', 'entities'],
    'Blocks': ['catalog', 'blocks'],
    'Items': ['catalog', 'items'],
    'Effects': ['catalog', 'effects'],
    'Logic / AI': ['logic', 'behaviors'],
    'Assets': ['overview', 'files'],
    'Data': ['overview', 'files'],
  };
  let stripHtml = (r.coverage_breakdown || []).map(p => {
    const cls = p.pct >= 90 ? 'cov-hi' : (p.pct >= 50 ? 'cov-mid' : 'cov-low');
    const tgt = chipMap[p.label];
    const onclick = tgt
      ? (tgt[0] === 'catalog' ? `onclick="jumpCatalogSub('${tgt[1]}')"` : `onclick="AUDIT_SUB='${tgt[1]}';setTab('${tgt[0]}')"`)
      : '';
    return `<span class="cov-chip clickable ${cls}" ${onclick} title="Bấm để xem chi tiết ${esc(p.label)}">${esc(p.label)}: <b>${p.have}/${p.total}</b> (${p.pct}%)</span>`;
  }).join('');
  if (r.vi_vn && r.vi_vn.total > 0) {
    const vc = r.vi_vn.pct >= 90 ? 'cov-hi' : (r.vi_vn.pct >= 40 ? 'cov-mid' : 'cov-low');
    stripHtml += `<span class="cov-chip clickable ${vc}" onclick="openViWorkbench()" title="Bấm để mở Trạm Việt hóa (xem key thiếu, đồng bộ từ Java & copy Brief dịch)">🇻🇳 Việt hóa: <b>${r.vi_vn.have}/${r.vi_vn.total}</b> (${r.vi_vn.pct}%)</span>`;
  }
  document.getElementById('covStrip').innerHTML = stripHtml;
  renderSnapshotStrip(r.snapshot_diff);
}

function renderSnapshotStrip(diff) {
  const el = document.getElementById('snapStrip');
  if (!el) return;
  if (!diff || !diff.has_snapshot) {
    el.style.display = 'none';
    el.innerHTML = '';
    return;
  }
  const fmtSigned = (v, unit, invertGood) => {
    if (!v) return '';
    const good = invertGood ? (v < 0) : (v > 0);
    const cls = good ? 'd-pos' : 'd-neg';
    const sign = v > 0 ? '+' : '';
    return `<span class="${cls}">${sign}${v}${unit || ''}</span>`;
  };
  const chips = [];
  if (diff.delta_score) chips.push(`Hoàn thiện ${fmtSigned(diff.delta_score, '%', false)}`);
  if (diff.delta_fail) chips.push(`Lỗi Đỏ ${fmtSigned(diff.delta_fail, '', true)}`);
  if (diff.delta_warn) chips.push(`Cảnh báo ${fmtSigned(diff.delta_warn, '', true)}`);
  if (diff.delta_vi_have) chips.push(`🇻🇳 ${fmtSigned(diff.delta_vi_have, ' keys', false)}`);
  for (const pd of (diff.pillar_diffs || []).slice(0, 4)) {
    chips.push(`${esc(pd.title)}: ${fmtSigned(pd.delta_have, '', false)}`);
  }
  const noteStr = diff.snapshot_note ? ` — "${esc(diff.snapshot_note)}"` : '';
  el.style.display = 'flex';
  el.innerHTML = `<span style="color:#7dd3fc;font-weight:700">📈 So với mốc ${esc(diff.snapshot_ts)}${noteStr} (${diff.snapshot_count} mốc):</span> ` +
    (chips.length ? chips.join(' ') : '<span class="d-neu">Chưa thay đổi kể từ mốc này</span>');
}

async function saveProgressSnapshot() {
  if (!REPORT) { toast('Hãy quét mod trước khi lưu mốc!'); return; }
  const note = prompt('Ghi chú ngắn cho mốc tiến độ này (có thể bỏ trống):', '') ?? '';
  const modId = document.getElementById('modSelect').value;
  const res = await fetch('/api/snapshot', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mod_id: modId, note }),
  });
  const data = await res.json();
  if (!data.ok) { toast('Lỗi lưu mốc: ' + (data.error || '')); return; }
  REPORT.snapshot_diff = data.diff;
  renderSnapshotStrip(data.diff);
  toast(`📌 Đã lưu mốc #${data.count} (${data.snapshot.score_pct}%) cho ${modId}!`);
}

async function openViWorkbench() {
  const dlg = document.getElementById('viDlg');
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  document.getElementById('viTitle').textContent = `🇻🇳 Trạm Việt hóa — ${modId}`;
  document.getElementById('viBadge').textContent = '...';
  document.getElementById('viStatus').textContent = '⏳ Đang đối chiếu en_us.json ↔ vi_vn.json...';
  document.getElementById('viTbody').innerHTML = '<tr><td colspan="3" class="empty">Đang tải...</td></tr>';
  document.getElementById('viSyncJavaBtn').style.display = 'none';
  document.getElementById('viSearch').value = '';
  dlg.showModal();
  const q = new URLSearchParams({ mod: modId });
  if (javaOv) q.set('java', javaOv);
  const res = await fetch('/api/vi_vn?' + q.toString());
  const data = await res.json();
  if (!data.ok) {
    document.getElementById('viStatus').textContent = '❌ ' + (data.error || 'Không tải được dữ liệu Việt hóa');
    return;
  }
  VI_DATA = data;
  document.getElementById('viBadge').textContent = `${data.vi_count}/${data.en_count} (${data.pct}%)`;
  document.getElementById('viStatus').textContent = data.missing_count
    ? `File đích: ${data.vi_file} · Còn thiếu ${data.missing_count} key chưa dịch` + (data.java_vi_available ? ` (có sẵn ${data.java_vi_available} key tiếng Việt trong bản Java!)` : '')
    : `✅ Tuyệt vời! Đã dịch đủ 100% (${data.vi_count}/${data.en_count} keys) trong ${data.vi_file}!`;
  const syncBtn = document.getElementById('viSyncJavaBtn');
  if (data.java_vi_available > 0) {
    syncBtn.style.display = 'inline-block';
    syncBtn.textContent = `⚡ Đồng bộ +${data.java_vi_available} key từ Java`;
  } else {
    syncBtn.style.display = 'none';
  }
  renderViTable();
}

function renderViTable() {
  const tb = document.getElementById('viTbody');
  if (!VI_DATA) return;
  const q = (document.getElementById('viSearch').value || '').trim().toLowerCase();
  const rows = (VI_DATA.missing_preview || []).filter(r => !q || (r.key + ' ' + r.en + ' ' + r.java_vi).toLowerCase().includes(q));
  if (!rows.length) {
    tb.innerHTML = `<tr><td colspan="3" class="empty">${VI_DATA.missing_count === 0 ? '🎉 Đã dịch đủ 100%!' : 'Không có key nào khớp từ khóa lọc.'}</td></tr>`;
    return;
  }
  tb.innerHTML = rows.map(r => `
    <tr>
      <td><code>${esc(r.key)}</code></td>
      <td>${esc(r.en)}</td>
      <td>${r.java_vi ? `<span style="color:#86efac">${esc(r.java_vi)}</span>` : '<span style="color:var(--muted)">—</span>'}</td>
    </tr>`).join('');
}

function copyViBrief() {
  if (VI_DATA && VI_DATA.brief) copyText(VI_DATA.brief, 'Đã copy Brief Việt hóa vào clipboard!');
}

function syncJavaViFromModal() {
  document.getElementById('viDlg').close();
  openAutofixModal('sync_java_vi_vn');
}

function jumpCatalogSub(subKey) {
  CAT_SUB = subKey;
  setTab('catalog');
}

function renderTabs() {
  const checks = REPORT ? REPORT.checks : [];
  document.getElementById('tabs').innerHTML = TAB_DEFS.map(([id, label]) => {
    if (id === 'catalog' || id === 'ui_screens') return `<div class="tab catalog-tab ${ACTIVE_TAB===id?'active':''}" onclick="setTab('${id}')">${label}</div>`;
    let subset = checks;
    if (id === 'overview') subset = checks.filter(x => (x.status === 'fail' || x.status === 'warn') && !LOGIC_CATS.has(x.category));
    else if (id === 'logic') subset = checks.filter(x => LOGIC_CATS.has(x.category));
    const fails = subset.filter(x => x.status === 'fail').length;
    const warns = subset.filter(x => x.status === 'warn').length;
    let badge = '';
    if (fails > 0) badge = `<span class="badge b-fail">${fails}</span>`;
    else if (warns > 0) badge = `<span class="badge b-warn">${warns}</span>`;
    else if (id === 'overview') badge = `<span class="badge b-pass">0</span>`;
    else if (subset.length > 0) badge = `<span class="badge b-info">${subset.length}</span>`;
    return `<div class="tab ${ACTIVE_TAB===id?'active':''}" onclick="setTab('${id}')">${label} ${badge}</div>`;
  }).join('');
}

function setTab(id) {
  if (ACTIVE_TAB !== id) AUDIT_SUB = 'all';
  ACTIVE_TAB = id;
  clearParticleTimers();
  renderTabs();
  const isAudit = (id !== 'catalog' && id !== 'ui_screens');
  document.getElementById('auditSection').style.display = isAudit ? 'block' : 'none';
  document.getElementById('catalogSection').style.display = (id === 'catalog') ? 'block' : 'none';
  document.getElementById('uiSection').style.display = (id === 'ui_screens') ? 'block' : 'none';
  document.getElementById('onlyIssuesWrap').style.display = (id === 'overview') ? 'none' : 'flex';
  if (id === 'catalog') loadAndRenderCatalog();
  else if (id === 'ui_screens') loadAndRenderUi();
  else renderTable();
}

function renderPillarsPanel() {
  const el = document.getElementById('pillarsPanel');
  const rows = (REPORT && REPORT.pillars) || [];
  const mxCnt = (REPORT && REPORT.mixin_map || []).length;
  const evCnt = (REPORT && REPORT.event_handlers || []).length;
  const cfgCnt = (REPORT && REPORT.config_entries || []).length;
  const vfxCnt = (REPORT && REPORT.shader_vfx || []).length;
  if (ACTIVE_TAB !== 'logic' || (!rows.length && !mxCnt && !evCnt && !cfgCnt && !vfxCnt)) {
    el.style.display = 'none';
    return;
  }
  el.style.display = 'block';
  const cards = rows.map((p, idx) => {
    const cls = p.pct >= 90 ? 'p-ok' : (p.pct >= 40 ? 'p-mid' : 'p-low');
    const col = p.pct >= 90 ? 'var(--pass)' : (p.pct >= 40 ? 'var(--warn)' : 'var(--fail)');
    const missHtml = (p.missing && p.missing.length)
      ? `<div class="pillar-miss">Thiếu: ${esc(p.missing.slice(0, 5).join(', '))}${p.missing.length > 5 ? ` (+${p.missing.length - 5})` : ''}</div>`
      : `<div style="font-size:11px;color:#86efac">✅ Đã đối chiếu đầy đủ trong Horizon!</div>`;
    const extraBtn = p.id === 'shader_vfx'
      ? `<button class="mini" onclick="openHooksModal('vfx')">🔎 Soi chi tiết VFX</button>`
      : '';
    return `
      <div class="pillar-card ${cls}">
        <div class="pillar-top">
          <strong>${esc(p.icon || '🧩')} ${esc(p.title)}</strong>
          <strong style="color:${col};white-space:nowrap">${p.have}/${p.total} (${p.pct}%)</strong>
        </div>
        <div class="bar" style="height:6px"><div class="bar-pass" style="width:${Math.max(0, Math.min(100, p.pct))}%;background:${col}"></div></div>
        <div class="pillar-det">${esc(p.detail || '')}</div>
        ${missHtml}
        <div style="display:flex;justify-content:flex-end;gap:6px;margin-top:auto">
          ${extraBtn}
          <button class="mini" onclick="copyPillarBrief(${idx})">🤖 Copy Brief trụ cột này</button>
        </div>
      </div>`;
  }).join('');
  const quickBtns = [];
  if (vfxCnt) quickBtns.push(`<button class="mini primary" onclick="openHooksModal('vfx')">✨ Bản đồ Shader &amp; VFX (${vfxCnt})</button>`);
  if (mxCnt || evCnt) quickBtns.push(`<button class="mini ${vfxCnt ? '' : 'primary'}" onclick="openHooksModal('${mxCnt ? 'mixins' : 'events'}')">⚡ Bản đồ Mixin (${mxCnt}) &amp; Event (${evCnt})</button>`);
  if (cfgCnt) quickBtns.push(`<button class="mini" onclick="openHooksModal('config')">⚙️ Xem Config Keys (${cfgCnt})</button>`);
  el.innerHTML = `
    <div class="pillars-head">
      <strong style="font-size:13.5px">🏛️ Ma trận 14 Trụ cột Hệ thống (gồm AI Goals + Shader/Post-Process/VFX — ${rows.length} nhóm có trong mod này)</strong>
      <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center">${quickBtns.join('')}</div>
    </div>
    <div class="pillars-grid">${cards}</div>`;
}

async function copyPillarBrief(idx) {
  const rows = (REPORT && REPORT.pillars) || [];
  const p = rows[idx];
  if (!p || !REPORT) return;
  const modId = document.getElementById('modSelect').value;
  const res = await fetch(`/api/ai_brief?mod=${encodeURIComponent(modId)}&type=pillar&id=${encodeURIComponent(p.id)}`);
  copyText(await res.text(), `Đã copy AI Brief chuyên sâu cho trụ cột "${p.title}"!`);
}

function openHooksModal(tab) {
  document.getElementById('hkSearch').value = '';
  renderHooksModal(tab || 'mixins');
  document.getElementById('hooksDlg').showModal();
}

function renderHooksModal(tab) {
  HOOKS_TAB = tab || 'mixins';
  if (!REPORT) return;
  const q = (document.getElementById('hkSearch').value || '').trim().toLowerCase();
  const vfx = REPORT.shader_vfx || [];
  const mix = REPORT.mixin_map || [];
  const evs = REPORT.event_handlers || [];
  const cfgs = REPORT.config_entries || [];
  document.getElementById('hkTabVfx').className = 'mini ' + (HOOKS_TAB === 'vfx' ? 'primary' : '');
  document.getElementById('hkTabMix').className = 'mini ' + (HOOKS_TAB === 'mixins' ? 'primary' : '');
  document.getElementById('hkTabEv').className = 'mini ' + (HOOKS_TAB === 'events' ? 'primary' : '');
  document.getElementById('hkTabCfg').className = 'mini ' + (HOOKS_TAB === 'config' ? 'primary' : '');
  document.getElementById('hkTabVfx').textContent = `✨ Shader & VFX (${vfx.length})`;
  document.getElementById('hkTabMix').textContent = `🧩 Mixins (${mix.length})`;
  document.getElementById('hkTabEv').textContent = `⚡ Event Hooks (${evs.length})`;
  document.getElementById('hkTabCfg').textContent = `⚙️ Config Keys (${cfgs.length})`;

  const body = document.getElementById('hkBody');
  if (HOOKS_TAB === 'vfx') {
    const arr = vfx.filter(v => !q || JSON.stringify(v).toLowerCase().includes(q));
    const passCnt = vfx.filter(v => v.rust_status === 'pass').length;
    const partCnt = vfx.filter(v => v.rust_status === 'partial').length;
    const missCnt = vfx.length - passCnt - partCnt;
    document.getElementById('hkSummary').textContent = `Hiển thị ${arr.length}/${vfx.length} hiệu ứng Shader/Post-Process/Ánh sáng động/VFX trong Java — ✅ Đã nối: ${passCnt} · 🟡 Một phần: ${partCnt} · ❌ Chưa có: ${missCnt}.`;
    body.innerHTML = arr.length ? arr.map(v => {
      const stCls = v.rust_status === 'pass' ? 'b-pass' : (v.rust_status === 'partial' ? 'b-warn' : 'b-fail');
      const stTxt = v.rust_status === 'pass' ? '✅ Đã nối' : (v.rust_status === 'partial' ? '🟡 Một phần' : '❌ Chưa có');
      const rdyTxt = v.horizon_ready === 'pipeline_ready'
        ? '<span class="prof-tag" style="color:#86efac">🟢 GPU Pipeline sẵn sàng</span>'
        : (v.horizon_ready === 'rust_api_ready'
            ? '<span class="prof-tag" style="color:#93c5fd">🟢 Làm thẳng Rust</span>'
            : '<span class="prof-tag" style="color:#d8b4fe">🟣 Cần WGSL pass</span>');
      return `
        <div class="prof-sec" style="margin-bottom:0">
          <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:5px">
            <span>
              <span class="badge ${stCls}" style="margin-right:6px">${stTxt}</span>
              <strong>${esc(v.icon || '✨')} ${esc(v.kind_label || v.kind)}</strong>
              <span style="color:var(--accent);margin-left:6px"><code>${esc(v.class)}</code></span>
              <span style="color:var(--muted);font-size:11px;margin-left:4px">(${esc(v.target)})</span>
            </span>
            <div style="display:flex;gap:5px;align-items:center">
              ${rdyTxt}
              <button class="mini" onclick="document.getElementById('hooksDlg').close();openCodeInspector('java','class:${esc(v.class)}')">📄 Java</button>
              <button class="mini good" onclick="copyContentBrief('vfx','${esc(v.id)}')">🤖 VFX Brief</button>
            </div>
          </div>
          <div style="font-size:11.5px;color:#cbd5e1"><b>Java API:</b> <code>${esc(v.api || '')}</code>${v.params ? ` · <b>Params:</b> <code>${esc(v.params)}</code>` : ''}</div>
          <div style="font-size:11.5px;color:${v.rust_status === 'pass' ? '#86efac' : '#fde68a'};margin-top:3px"><b>Horizon:</b> ${esc(v.rust_note || '')}</div>
          ${v.rust_status !== 'pass' && v.horizon_hint ? `<div style="font-size:11px;color:var(--muted);margin-top:2px">💡 ${esc(v.horizon_hint)}</div>` : ''}
        </div>`;
    }).join('') : '<div class="empty">Không có hiệu ứng Shader / VFX nào khớp bộ lọc.</div>';
  } else if (HOOKS_TAB === 'mixins') {
    const arr = mix.filter(m => !q || JSON.stringify(m).toLowerCase().includes(q));
    document.getElementById('hkSummary').textContent = `Hiển thị ${arr.length}/${mix.length} Mixin — mỗi mục cho thấy chính xác class Vanilla & hàm nào bị mod móc vào.`;
    body.innerHTML = arr.length ? arr.map(m => {
      const tgts = (m.targets || []).join(', ') || '(chưa rõ target)';
      const hks = (m.hooks || []).map(h => `<span class="prof-tag">${esc(h)}</span>`).join('');
      const acc = (m.accessors || []).map(a => `<span class="prof-tag">@Accessor ${esc(a)}</span>`).join('');
      return `
        <div class="prof-sec" style="margin-bottom:0">
          <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:5px">
            <span><strong>${esc(m.mixin)}</strong> <span style="color:var(--accent)">→ ${esc(tgts)}</span></span>
            <div style="display:flex;gap:5px">
              <button class="mini" onclick="document.getElementById('hooksDlg').close();openCodeInspector('java','class:${esc(m.mixin)}')">📄 Java</button>
              <button class="mini good" onclick="copyContentBrief('mixin','${esc(m.mixin)}')">🤖 Mixin Brief</button>
            </div>
          </div>
          <div class="prof-tags">${hks}${acc || (!hks ? '<span style="font-size:11px;color:var(--muted)">(Không có @Inject/@Redirect tường minh)</span>' : '')}</div>
        </div>`;
    }).join('') : '<div class="empty">Không có Mixin nào khớp bộ lọc.</div>';
  } else if (HOOKS_TAB === 'events') {
    const arr = evs.filter(e => !q || JSON.stringify(e).toLowerCase().includes(q));
    document.getElementById('hkSummary').textContent = `Hiển thị ${arr.length}/${evs.length} @SubscribeEvent / Event Callback hooks.`;
    body.innerHTML = arr.length ? arr.map(e => `
      <div class="prof-sec" style="margin-bottom:0;display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">
        <div><strong style="color:#fcd34d">${esc(e.event)}</strong> <span style="color:var(--muted)">←</span> <code>${esc(e.class)}#${esc(e.method)}</code></div>
        <button class="mini" onclick="document.getElementById('hooksDlg').close();openCodeInspector('java','class:${esc(e.class)}')">📄 Xem Java</button>
      </div>`).join('') : '<div class="empty">Không có Event Hook nào khớp bộ lọc.</div>';
  } else {
    const arr = cfgs.filter(c => !q || JSON.stringify(c).toLowerCase().includes(q));
    document.getElementById('hkSummary').textContent = `Hiển thị ${arr.length}/${cfgs.length} biến Config & giá trị mặc định trong Java.`;
    body.innerHTML = arr.length ? arr.map(c => `
      <div class="prof-sec" style="margin-bottom:0;display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">
        <div><code>${esc(c.class)}.<b>${esc(c.key)}</b></code></div>
        <code style="color:#86efac">= ${esc(c.default)}</code>
      </div>`).join('') : '<div class="empty">Không có Config key nào khớp bộ lọc.</div>';
  }
}

function renderTable() {
  const tb = document.getElementById('tbody');
  if (!REPORT) return;
  renderPillarsPanel();
  const q = document.getElementById('searchBox').value.trim().toLowerCase();
  const onlyIss = document.getElementById('onlyIssues').checked;

  // Base set for the active workspace tab
  let base = REPORT.checks;
  if (ACTIVE_TAB === 'overview') {
    base = base.filter(x => x.status === 'fail' || x.status === 'warn');
  } else if (ACTIVE_TAB === 'logic') {
    base = base.filter(x => LOGIC_CATS.has(x.category));
  }

  // Build dynamic compact sub-pills (ONLY categories that actually have items in this tab!)
  const catCounts = {};
  for (const x of base) catCounts[x.category] = (catCounts[x.category] || 0) + 1;
  const catsPresent = Object.keys(catCounts);
  if (AUDIT_SUB !== 'all' && !catCounts[AUDIT_SUB]) AUDIT_SUB = 'all';
  const spEl = document.getElementById('subPills');
  if (catsPresent.length > 1) {
    spEl.style.display = 'flex';
    spEl.innerHTML = `<span class="sub-pill ${AUDIT_SUB==='all'?'active':''}" onclick="AUDIT_SUB='all';renderTable()">Tất cả (${base.length})</span>` +
      catsPresent.map(cat => `<span class="sub-pill ${AUDIT_SUB===cat?'active':''}" onclick="AUDIT_SUB='${esc(cat)}';renderTable()">${esc(CAT_VI[cat] || cat)} (${catCounts[cat]})</span>`).join('');
  } else {
    spEl.style.display = 'none';
  }

  let items = AUDIT_SUB === 'all' ? base : base.filter(x => x.category === AUDIT_SUB);
  if (onlyIss && ACTIVE_TAB !== 'overview') items = items.filter(x => x.status === 'fail' || x.status === 'warn');
  if (q) items = items.filter(x => JSON.stringify(x).toLowerCase().includes(q));

  const rank = { fail: 0, warn: 1, pass: 2, info: 3 };
  items = [...items].sort((a, b) => (rank[a.status] ?? 9) - (rank[b.status] ?? 9));

  if (!items.length) {
    tb.innerHTML = `<tr><td colspan="5" class="empty">${ACTIVE_TAB === 'overview' ? '🎉 Tuyệt vời! Mod này hiện không có lỗi Đỏ hay cảnh báo Vàng nào!' : 'Không có mục nào khớp bộ lọc.'}</td></tr>`;
    return;
  }

  tb.innerHTML = items.map(c => {
    const iconImg = c.icon
      ? `<img class="pixel-icon" src="${esc(c.icon)}" width="28" height="28" loading="lazy" onerror="this.style.display='none'">`
      : (c.icon_java ? `<img class="pixel-icon" src="${esc(c.icon_java)}" width="28" height="28" loading="lazy" onerror="this.style.display='none'">` : '');
    const diffHtml = (c.icon && c.icon_java)
      ? `<div class="diff-icons">Java <img class="pixel-icon" src="${esc(c.icon_java)}" width="32" height="32" loading="lazy"> ≠ Rust <img class="pixel-icon" src="${esc(c.icon)}" width="32" height="32" loading="lazy"></div>`
      : '';
    const btns = [];
    if (c.model3d) {
      const mParts = c.model3d.includes(':') ? c.model3d.split(':', 2) : ['entity', c.model3d];
      btns.push(`<button class="mini primary" onclick="openModel3d('${esc(mParts[1])}','${esc(mParts[0])}')">🎲 Xem 3D</button>`);
    }
    if (c.audio) btns.push(`<button class="mini" onclick="playSound('${esc(c.audio)}')">▶ Nghe</button>`);
    if (c.fix_action && (c.status === 'fail' || c.status === 'warn')) btns.push(`<button class="mini good" onclick="openAutofixModal('${esc(c.fix_action)}')">⚡ Tự sửa</button>`);
    if (c.status === 'fail' || c.status === 'warn') btns.push(`<button class="mini" onclick="copyCheckBrief('${esc(c.id)}')">🤖 Gửi AI sửa</button>`);
    if (c.category === 'behaviors' && c.id.startsWith('behavior:')) {
      const bcls = c.id.split(':').pop();
      btns.push(`<button class="mini" onclick="openCodeInspector('java','class:${esc(bcls)}')">📄 Xem Java</button>`);
    }
    const locHtml = c.location
      ? `<div><span class="loc" title="Nhấp để soi code trực tiếp" onclick="openCodeInspector('rust','${esc(c.location)}')">📄 ${esc(c.location)}</span></div>`
      : '';

    return `
    <tr class="row-${esc(c.status)}">
      <td><span class="pill p-${esc(c.status)}">${esc(STATUS_VI[c.status] || c.status)}</span></td>
      <td style="font-size:11.5px;color:#cbd5e1">${esc(CAT_VI[c.category] || c.category)}</td>
      <td>
        <div class="row-title-flex">
          ${iconImg}
          <div style="min-width:0;flex:1">
            <strong>${esc(c.title)}</strong>
            ${diffHtml}
            ${locHtml}
            ${c.detail ? `<span class="det">${esc(c.detail)}</span>` : ''}
            ${c.suggestion ? `<span class="sug">💡 ${esc(c.suggestion)}</span>` : ''}
            ${btns.length ? `<div class="row-actions">${btns.join('')}</div>` : ''}
          </div>
        </div>
      </td>
      <td>${c.java_val ? `<code>${esc(c.java_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
      <td>${c.rust_val ? `<code>${esc(c.rust_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
    </tr>`;
  }).join('');
}

// ---------------------------------------------------------------------------
// Visual Catalog + Batch Port + Live Animated Particle Sprites
// ---------------------------------------------------------------------------
async function loadAndRenderCatalog() {
  const grid = document.getElementById('catGrid');
  if (!CATALOG) {
    grid.innerHTML = '<div class="empty" style="grid-column:1/-1">⏳ Đang tải Visual Catalog (icon, model 3D block & entity, particle, audio)...</div>';
    const modId = document.getElementById('modSelect').value;
    const javaOv = document.getElementById('javaOverride').value.trim();
    const q = new URLSearchParams({ mod: modId });
    if (javaOv) q.set('java', javaOv);
    const res = await fetch('/api/catalog?' + q.toString());
    const catData = await res.json();
    if (modId !== document.getElementById('modSelect').value) return;
    CATALOG = catData;
  }
  renderCatalog();
}

function updateBatchBar() {
  const n = BATCH_SEL.size;
  document.getElementById('batchCountLbl').textContent = `Đã chọn: ${n} mục`;
  const btn = document.getElementById('batchPortBtn');
  btn.textContent = `⚡ Port hàng loạt (${n})`;
  btn.disabled = n === 0;
  const bbtn = document.getElementById('batchBriefBarBtn');
  if (bbtn) {
    bbtn.textContent = `🤖 Copy Batch Brief (${n})`;
    bbtn.disabled = n === 0;
  }
}

async function copyBatchBriefNow(itemsOverride) {
  const items = itemsOverride || Array.from(BATCH_SEL.values());
  if (!items.length) return;
  const modId = document.getElementById('modSelect').value;
  const res = await fetch('/api/batch_brief', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mod_id: modId, items }),
  });
  copyText(await res.text(), `Đã copy Batch AI Port Brief cho ${items.length} mục!`);
}

function toggleBatchItem(kind, id, checked) {
  const k = `${kind}:${id}`;
  if (checked) BATCH_SEL.set(k, { kind, id });
  else BATCH_SEL.delete(k);
  const card = document.querySelector(`[data-ckey="${k}"]`);
  if (card) card.classList.toggle('selected', checked);
  updateBatchBar();
}

function batchSelectVisibleMissing() {
  if (!CATALOG) return;
  const q = document.getElementById('catSearch').value.trim().toLowerCase();
  const arr = (CATALOG[CAT_SUB] || []).filter(x =>
    !x.ported && ['entity','block','item','effect'].includes(x.kind) &&
    (!q || (x.id + ' ' + x.name).toLowerCase().includes(q))
  ).slice(0, 60);
  for (const x of arr) BATCH_SEL.set(`${x.kind}:${x.id}`, { kind: x.kind, id: x.id });
  renderCatalog();
}

function batchClear() {
  BATCH_SEL.clear();
  renderCatalog();
}

function renderCatalog() {
  if (!CATALOG) return;
  clearParticleTimers();
  const omEl = document.getElementById('omeletStatus');
  if (omEl) {
    const om = CATALOG.omelet_pack || {};
    omEl.innerHTML = om.found
      ? `🍳 <strong>Modded Omelet</strong>: đã gắn (<b>${om.egg_count} trứng</b> từ <code>${esc((om.packs || []).join(', '))}</code>) — Port / Port hàng loạt sẽ tự lấy icon trứng!`
      : `🍳 Muốn tự lấy icon trứng đẹp khi Port? Thả file <code>.zip</code> Modded Omelet vào <code>.local/modded-omelet.zip</code>.`;
  }
  const subDefs = [
    ['entities', '🦕 Quái / Mob'],
    ['blocks', '🧱 Block (3D)'],
    ['items', '⚔️ Đồ & Vũ khí'],
    ['projectiles', '🏹 Đạn / Vật thể'],
    ['effects', '🧪 Hiệu ứng'],
    ['particles', '✨ Hạt (Particle)'],
    ['sounds', '🔊 Âm thanh'],
    ['extras', '✨ Kỹ năng / Phù phép / Slot'],
  ];
  const nonEmptySubs = subDefs.filter(([k]) => (CATALOG[k] || []).length > 0);
  if (nonEmptySubs.length && !(CATALOG[CAT_SUB] || []).length) {
    CAT_SUB = nonEmptySubs[0][0];
  }
  document.getElementById('catSubTabs').innerHTML = nonEmptySubs.map(([k, lbl]) => {
    const arr = CATALOG[k] || [];
    const portedCnt = arr.filter(x => x.ported).length;
    return `<button class="mini ${CAT_SUB===k?'primary':''}" onclick="CAT_SUB='${k}';renderCatalog()">${lbl} (${portedCnt}/${arr.length})</button>`;
  }).join('');

  const q = document.getElementById('catSearch').value.trim().toLowerCase();
  const pf = document.getElementById('catPortFilter').value;
  let arr = CATALOG[CAT_SUB] || [];
  if (pf === 'ported') arr = arr.filter(x => x.ported);
  else if (pf === 'missing') arr = arr.filter(x => !x.ported);
  if (q) arr = arr.filter(x => (x.id + ' ' + x.name).toLowerCase().includes(q));

  const totalMatch = arr.length;
  const shown = arr.slice(0, 120);
  const subTitle = (subDefs.find(([k]) => k === CAT_SUB) || ['', CAT_SUB])[1];
  document.getElementById('catStatus').textContent = nonEmptySubs.length
    ? `Đang xem ${shown.length}/${totalMatch} mục trong ${subTitle}` + (totalMatch > 120 ? ' — gõ tìm kiếm để lọc nhanh hơn.' : '')
    : 'Mod này là mod hệ thống / giao diện (không đăng ký mob/block/item riêng) — hãy xem ở tab 🖥️ Giao diện & Sách hoặc 🧠 Logic & Code!';
  updateBatchBar();

  const grid = document.getElementById('catGrid');
  if (!shown.length) {
    grid.innerHTML = nonEmptySubs.length
      ? '<div class="empty" style="grid-column:1/-1">Không có mục nào khớp bộ lọc.</div>'
      : '<div class="empty" style="grid-column:1/-1">Mod này tập trung vào Giao diện (UI) &amp; Cơ chế — bấm tab <b>🖥️ Giao diện &amp; Sách</b> hoặc <b>🧠 Logic &amp; Code</b> để xem chi tiết!</div>';
    return;
  }

  grid.innerHTML = shown.map((item, idx) => {
    const portable = ['entity', 'block', 'item', 'effect'].includes(item.kind);
    const ckey = `${item.kind}:${item.id}`;
    const isSel = BATCH_SEL.has(ckey);
    const cls = (item.ported ? 'ported' : 'missing') + (isSel ? ' selected' : '');
    const badge = item.ported ? '<span class="pill p-pass">Đã port</span>' : '<span class="pill p-fail">Chưa port</span>';
    const chkHtml = (!item.ported && portable)
      ? `<input type="checkbox" class="vcard-chk" ${isSel?'checked':''} onchange="toggleBatchItem('${esc(item.kind)}','${esc(item.id)}',this.checked)" title="Chọn để Port hàng loạt">`
      : '';
    let iconEl = '';
    const pImgId = (item.frames && item.frames.length > 1) ? `pimg_${idx}` : '';
    if (item.icon) {
      iconEl = `<img ${pImgId ? `id="${pImgId}"` : ''} class="vcard-icon" src="${esc(item.icon)}" loading="lazy" onerror="this.outerHTML='<div class=vcard-placeholder>📦</div>'">`;
    } else if (item.kind === 'sound') {
      iconEl = `<div class="vcard-placeholder">🔊</div>`;
    } else if (item.kind === 'effect') {
      iconEl = `<div class="vcard-placeholder" style="background:${esc(item.color || '#1e293b')}33;border-color:${esc(item.color || '#64748b')}">🧪</div>`;
    } else if (item.kind === 'extra') {
      const exIco = item.id.startsWith('slot:') ? '💍' : (item.id.startsWith('ability:') ? '⚡' : (item.id.startsWith('enchant:') ? '✨' : '🧪'));
      iconEl = `<div class="vcard-placeholder">${exIco}</div>`;
    } else {
      iconEl = `<div class="vcard-placeholder">${item.kind === 'particle' ? '✨' : '📦'}</div>`;
    }
    const swatch = item.color ? `<span class="swatch" style="background:${esc(item.color)}"></span>` : '';
    const btns = [];
    if (item.has_3d) {
      const mKind = (item.kind === 'block' || item.kind === 'item') ? item.kind : 'entity';
      const lbl3d = item.has_baby ? '🎲 3D (Lớn+Baby)' : ('🎲 3D' + (item.anim_count ? ' + Anim' : ''));
      btns.push(`<button class="mini primary" onclick="openModel3d('${esc(item.id)}','${esc(mKind)}')">${lbl3d}</button>`);
    }
    if (item.kind === 'entity' && item.profile) {
      btns.push(`<button class="mini" onclick="openMobProfile('${esc(item.id)}')">🔎 Hồ sơ</button>`);
    }
    if (item.audio) btns.push(`<button class="mini" onclick="playSound('${esc(item.audio)}')">▶ Nghe</button>`);
    if (!item.ported && portable) btns.push(`<button class="mini good" onclick="openPortModal('${esc(item.kind)}','${esc(item.id)}')">⚡ Port</button>`);
    if (portable) {
      btns.push(`<button class="mini" onclick="openCodeInspector('java','${esc(item.kind)}:${esc(item.id)}')">📄 Java</button>`);
      btns.push(`<button class="mini" onclick="copyContentBrief('${esc(item.kind)}','${esc(item.id)}')">🤖 Brief</button>`);
    } else if (item.kind === 'extra') {
      btns.push(`<button class="mini" onclick="copyExtraBrief('${esc(item.id)}','${esc(item.name)}','${esc(item.meta || '')}')">🤖 Brief</button>`);
    }
    return `
      <div class="vcard ${cls}" data-ckey="${esc(ckey)}">
        ${chkHtml}
        <div class="vcard-head">
          ${iconEl}
          <div style="min-width:0;flex:1">
            <div class="vcard-title" title="${esc(item.name)}">${esc(item.name)}</div>
            <div class="vcard-id">${esc(item.id)}</div>
          </div>
        </div>
        <div class="vcard-meta">${badge} ${swatch} ${item.meta ? `<span>${esc(item.meta)}</span>` : ''}</div>
        <div class="vcard-btns">${btns.join('')}</div>
      </div>`;
  }).join('');

  // Start lightweight frame-cycling for visible multi-frame Vanilla Particles
  if (CAT_SUB === 'particles') {
    shown.forEach((item, idx) => {
      if (item.frames && item.frames.length > 1) {
        let fi = 0;
        const timer = setInterval(() => {
          const el = document.getElementById('pimg_' + idx);
          if (!el) return;
          fi = (fi + 1) % item.frames.length;
          el.src = item.frames[fi];
        }, 220);
        PARTICLE_TIMERS.push(timer);
      }
    });
  }
}

// ---------------------------------------------------------------------------
// UI & Screens Visual Gallery + Interactive GUI Previewer + Guidebook Flipper
// ---------------------------------------------------------------------------
async function loadAndRenderUi() {
  if (!UI_DATA) {
    document.getElementById('uiCountsLbl').textContent = '⏳ Đang tải danh sách UI, Screens & GUI sprites...';
    document.getElementById('uiScreenGrid').innerHTML = '';
    document.getElementById('uiSpriteGrid').innerHTML = '';
    const modId = document.getElementById('modSelect').value;
    const javaOv = document.getElementById('javaOverride').value.trim();
    const q = new URLSearchParams({ mod: modId });
    if (javaOv) q.set('java', javaOv);
    const res = await fetch('/api/ui_screens?' + q.toString());
    UI_DATA = await res.json();
  }
  const d = UI_DATA;
  const pScr = (d.screens || []).filter(s => s.ported).length;
  document.getElementById('uiCountsLbl').textContent =
    `🖥️ ${(d.screens || []).length} Screens (${pScr} có dấu vết Rust) · 🖼️ ${d.ported_tex_count}/${d.total_tex_count} GUI PNGs` +
    ((d.book_pages || []).length ? ` · 📖 ${d.book_pages.length} trang ảnh` : '') +
    ((d.text_books || []).length ? ` · 📚 ${d.text_books.length} chương sách chữ` : '');

  // Populate group filter
  const groups = Array.from(new Set((d.textures || []).map(t => t.group))).sort();
  document.getElementById('uiGroupSel').innerHTML =
    `<option value="all">Tất cả thư mục GUI (${(d.textures || []).length})</option>` +
    groups.map(g => `<option value="${esc(g)}">${esc(g)} (${d.textures.filter(t => t.group === g).length})</option>`).join('');

  // Render Screen cards
  const sgrid = document.getElementById('uiScreenGrid');
  if (!(d.screens || []).length) {
    sgrid.innerHTML = '<div class="empty" style="grid-column:1/-1">Mod này không khai báo class *Screen / GUI riêng trong Java (chỉ xem GUI textures bên dưới nếu có).</div>';
  } else {
    sgrid.innerHTML = d.screens.map((s, idx) => {
      const badge = s.ported ? '<span class="pill p-pass">Có trong Rust</span>' : '<span class="pill p-fail">Chưa port</span>';
      const thumb = s.primary_tex
        ? `<img class="ui-thumb" src="${esc(s.primary_tex)}" loading="lazy">`
        : `<span style="color:var(--muted);font-size:12px">Không có PNG nền riêng</span>`;
      const meta = [`${s.width}×${s.height}`];
      if (s.slots && s.slots.length) meta.push(`${s.slots.length} slots`);
      if (s.textures && s.textures.length) meta.push(`${s.textures.length} PNGs`);
      return `
        <div class="ui-card">
          <div class="ui-thumb-wrap" onclick="openUiScreenModal(${idx})" title="Bấm để phóng to & xem khung Slot">${thumb}</div>
          <div style="display:flex;justify-content:space-between;align-items:center;gap:6px">
            <strong style="font-size:13px">${esc(s.name)}</strong>
            ${badge}
          </div>
          <div style="font-size:11px;color:var(--muted)"><code>${esc(s.id)}</code> · ${esc(meta.join(' · '))}</div>
          <div style="display:flex;gap:5px;flex-wrap:wrap;margin-top:auto">
            <button class="mini primary" onclick="openUiScreenModal(${idx})">🖥️ Xem UI</button>
            ${s.has_java_src ? `<button class="mini" onclick="openCodeInspector('java','class:${esc(s.id)}')">📄 Xem Java</button>` : ''}
            <button class="mini" onclick="copyContentBrief('screen','${esc(s.id)}')">🤖 UI Brief</button>
          </div>
        </div>`;
    }).join('');
  }

  // Book / Guidebook flipper (Image pages)
  const bp = d.book_pages || [];
  if (bp.length) {
    BOOK_IDX = 0;
    document.getElementById('uiBookPanel').style.display = 'block';
    renderBookPage();
  } else {
    document.getElementById('uiBookPanel').style.display = 'none';
  }
  // JSON+TXT Book Reader (e.g., Alex's Mobs Animal Dictionary)
  const tb = d.text_books || [];
  if (tb.length) {
    TEXT_BOOK_IDX = 0;
    document.getElementById('uiTextBookPanel').style.display = 'block';
    document.getElementById('tbSel').innerHTML = tb.map((b, i) =>
      `<option value="${i}">${esc(b.title)}${b.entity ? ' 🐾' : ''}</option>`
    ).join('');
    renderTextBook();
  } else {
    document.getElementById('uiTextBookPanel').style.display = 'none';
  }
  renderUiSprites();
}

function selectTextBook(idx) {
  const tb = (UI_DATA && UI_DATA.text_books) || [];
  if (!tb.length) return;
  TEXT_BOOK_IDX = Math.max(0, Math.min(tb.length - 1, idx));
  renderTextBook();
}

function textBookStep(delta) {
  const tb = (UI_DATA && UI_DATA.text_books) || [];
  if (!tb.length) return;
  TEXT_BOOK_IDX = (TEXT_BOOK_IDX + delta + tb.length) % tb.length;
  renderTextBook();
}

function renderTextBook() {
  const tb = (UI_DATA && UI_DATA.text_books) || [];
  if (!tb.length) return;
  const ch = tb[TEXT_BOOK_IDX];
  document.getElementById('tbSel').value = String(TEXT_BOOK_IDX);
  document.getElementById('tbookTitle').textContent = `📚 ${ch.title} (${ch.id})`;
  document.getElementById('tbPageLbl').textContent = `${TEXT_BOOK_IDX + 1} / ${tb.length}`;
  document.getElementById('tbBody').textContent = ch.text || '(Trang này không có nội dung chữ)';
  const btn3d = document.getElementById('tb3dBtn');
  btn3d.style.display = ch.entity ? 'inline-block' : 'none';
  const recEl = document.getElementById('tbRecipes');
  if (ch.recipes && ch.recipes.length) {
    recEl.style.display = 'flex';
    recEl.innerHTML = '<span>🧪 Công thức đính kèm:</span>' + ch.recipes.map(r => `<code>${esc(r)}</code>`).join('');
  } else {
    recEl.style.display = 'none';
  }
}

function openTextBookEntity3d() {
  const tb = (UI_DATA && UI_DATA.text_books) || [];
  const ch = tb[TEXT_BOOK_IDX];
  if (ch && ch.entity) openModel3d(ch.entity, 'entity');
}

function copyExtraBrief(id, name, meta) {
  const modId = document.getElementById('modSelect').value;
  const text = [
    `# Yêu cầu Port mục mở rộng \`${id}\` (${name}) cho mod \`${modId}\``,
    `- **Loại**: ${meta}`,
    ``,
    `Hãy tìm khai báo Java tương ứng của \`${id}\` và port sang Horizon (Rust + JSON 26.3).`,
  ].join('\n');
  copyText(text, `Đã copy AI Brief cho ${name}!`);
}

function openMobProfile(eid) {
  const ent = ((CATALOG && CATALOG.entities) || []).find(x => x.id === eid);
  const prof = (ent && ent.profile) || ((REPORT && REPORT.mob_profiles) || {})[eid];
  if (!prof) { toast('Không tìm thấy hồ sơ Java chi tiết cho ' + eid); return; }
  MOB_PROF_CUR = { eid, ent, prof };
  document.getElementById('mpTitle').textContent = `🧬 Hồ sơ Mob: ${(ent && ent.name) || eid} (${eid})`;
  document.getElementById('mpClass').textContent = prof.class || '';
  document.getElementById('mp3dBtn').style.display = (ent && ent.has_3d) ? 'inline-block' : 'none';
  document.getElementById('mpJavaBtn').style.display = prof.class ? 'inline-block' : 'none';
  document.getElementById('mpAiBriefBtn').style.display = (prof.ai_total_count || (prof.ai_goals || []).length) ? 'inline-block' : 'none';

  const flags = [
    ['tameable', '🐾 Thuần hóa (Tameable)'],
    ['rideable', '🏇 Cưỡi được (Rideable)'],
    ['baby', '🐣 Có Con non (Baby)'],
    ['multipart', '🐉 Đa phần (Multipart)'],
    ['has_variants', '🎨 Biến thể (Variants)'],
    ['interact', '🖱️ Tương tác phải chuột'],
    ['natural_spawn', '🌍 Spawn tự nhiên'],
  ];
  const chipsHtml = `<div class="prof-chips">` + flags.map(([k, lbl]) =>
    `<span class="prof-chip ${prof[k] ? 'on' : ''}">${prof[k] ? '✓ ' : ''}${lbl}</span>`
  ).join('') + `</div>`;

  const parity = prof.ai_parity || [];
  const goals = prof.ai_goals || [];
  const aiTot = prof.ai_total_count || goals.length;
  const aiPorted = prof.ai_ported_count || 0;
  const aiPct = prof.ai_pct ?? 0;
  const goalsHtml = `<div class="prof-sec"><h4>🧠 Đối chiếu AI Goals Java ↔ Rust (${aiTot ? `${aiPorted}/${aiTot} · ${aiPct}%` : '0'})</h4>` +
    (parity.length
      ? `<div class="prof-tags">${parity.map(r => r.ported
          ? `<span class="prof-tag" style="border-color:rgba(34,197,94,.5);color:#86efac" title="Khớp với ${esc(r.match)} trong Rust">✅ ${esc(r.goal)} → ${esc(r.match)}</span>`
          : `<span class="prof-tag" style="border-color:rgba(239,68,68,.45);color:#fca5a5" title="Chưa thấy trong Rust">⬜ ${esc(r.goal)}</span>`
        ).join('')}</div>`
      : (goals.length
          ? `<div class="prof-tags">${goals.map(g => `<span class="prof-tag">${esc(g)}</span>`).join('')}</div>`
          : `<span style="font-size:12px;color:var(--muted)">Entity không có AI Goal riêng (vật thể / hiệu ứng / tổ trứng)</span>`)) +
    ((prof.rust_ai_goals || []).length
      ? `<div style="margin-top:7px;font-size:11.5px;color:var(--muted)">🦀 Rust Goals đã đăng ký (${prof.rust_ai_goals.length}): ${prof.rust_ai_goals.map(rg => `<code>${esc(rg)}</code>`).join(' ')}</div>`
      : '') +
    `</div>`;

  const foods = prof.food_items || [];
  const foodsHtml = `<div class="prof-sec"><h4>🍖 Thức ăn / Thuần hóa (isFood)</h4>` +
    (foods.length ? `<div class="prof-tags">${foods.map(f => `<span class="prof-tag">${esc(f)}</span>`).join('')}</div>` : `<span style="font-size:12px;color:var(--muted)">Không có / không ăn</span>`) +
    `</div>`;

  const sndEntries = Object.entries(prof.sounds || {});
  const sndHtml = `<div class="prof-sec"><h4>🔊 Âm thanh (Ambient / Hurt / Death)</h4>` +
    (sndEntries.length ? `<div class="prof-tags">${sndEntries.map(([k, v]) => `<span class="prof-tag">${esc(k)}: ${esc(v)}</span>`).join('')}</div>` : `<span style="font-size:12px;color:var(--muted)">Chưa trích xuất được sound override</span>`) +
    `</div>`;

  const layers = prof.render_layers || [];
  const layHtml = `<div class="prof-sec"><h4>✨ Render Layers đính kèm (${layers.length})</h4>` +
    (layers.length ? `<div class="prof-tags">${layers.map(l => `<span class="prof-tag clickable" onclick="document.getElementById('mobProfileDlg').close();openCodeInspector('java','class:${esc(l)}')" title="Bấm để xem source Layer Java">📄 ${esc(l)}</span>`).join('')}</div>` : `<span style="font-size:12px;color:var(--muted)">Không có RenderLayer riêng</span>`) +
    `</div>`;

  const spawns = prof.spawns || [];
  const spawnHtml = spawns.length
    ? `<div class="prof-sec"><h4>🌍 Spawn tự nhiên (${spawns.length} quy tắc Biome)</h4><div class="prof-tags">${spawns.map(sp => `<span class="prof-tag">${esc(sp.biomes || 'biomes')} · w=${sp.weight} (${sp.min}–${sp.max})</span>`).join('')}</div></div>`
    : '';

  document.getElementById('mpBody').innerHTML = chipsHtml + goalsHtml + foodsHtml + sndHtml + layHtml + spawnHtml;
  document.getElementById('mobProfileDlg').showModal();
}

function openMobProfile3d() {
  if (!MOB_PROF_CUR) return;
  document.getElementById('mobProfileDlg').close();
  openModel3d(MOB_PROF_CUR.eid, 'entity');
}
async function openMobProfileLiveCapture() {
  if (!MOB_PROF_CUR) return;
  const eid = MOB_PROF_CUR.eid;
  document.getElementById('mobProfileDlg').close();
  await openModel3d(eid, 'entity');
  captureLiveInGame();
}
function openMobProfileJava() {
  if (!MOB_PROF_CUR || !MOB_PROF_CUR.prof.class) return;
  document.getElementById('mobProfileDlg').close();
  openCodeInspector('java', 'class:' + MOB_PROF_CUR.prof.class);
}
function copyMobProfileBrief() {
  if (!MOB_PROF_CUR) return;
  copyContentBrief('entity', MOB_PROF_CUR.eid);
}
function copyMobAiBrief() {
  if (!MOB_PROF_CUR) return;
  copyContentBrief('mob_ai', MOB_PROF_CUR.eid);
}

function bookStep(delta) {
  if (!UI_DATA || !(UI_DATA.book_pages || []).length) return;
  const n = UI_DATA.book_pages.length;
  BOOK_IDX = (BOOK_IDX + delta + n) % n;
  renderBookPage();
}

function renderBookPage() {
  const bp = (UI_DATA && UI_DATA.book_pages) || [];
  if (!bp.length) return;
  const p = bp[BOOK_IDX];
  document.getElementById('bookTitle').textContent = `📖 Guidebook / Sách: ${p.id} (${p.width}×${p.height})`;
  document.getElementById('bookPageLbl').textContent = `${BOOK_IDX + 1} / ${bp.length}`;
  document.getElementById('bookImg').src = p.url;
}

function renderUiSprites() {
  if (!UI_DATA) return;
  const grp = document.getElementById('uiGroupSel').value;
  const q = document.getElementById('uiSearch').value.trim().toLowerCase();
  let arr = UI_DATA.textures || [];
  if (grp !== 'all') arr = arr.filter(t => t.group === grp);
  if (q) arr = arr.filter(t => t.id.toLowerCase().includes(q));
  const shown = arr.slice(0, 120);
  document.getElementById('uiSpriteCount').textContent = `Hiển thị ${shown.length}/${arr.length} file PNG`;
  const grid = document.getElementById('uiSpriteGrid');
  if (!shown.length) {
    grid.innerHTML = '<div class="empty" style="grid-column:1/-1">Không có GUI texture nào khớp bộ lọc.</div>';
    return;
  }
  grid.innerHTML = shown.map(t => {
    const b = t.ported ? '<span class="pill p-pass">Ported</span>' : '<span class="pill p-fail">Java only</span>';
    return `
      <div class="ui-sprite-card" onclick="openUiTextureModal('${esc(t.id)}','${esc(t.url)}',${t.width},${t.height})">
        <div class="ui-sprite-box"><img class="ui-thumb" src="${esc(t.url)}" loading="lazy"></div>
        <div style="font-size:11px;font-family:monospace;word-break:break-all;color:#cbd5e1">${esc(t.id.split('/').pop())}</div>
        <div style="font-size:10.5px;color:var(--muted);display:flex;justify-content:center;gap:6px;align-items:center">${t.width}×${t.height} ${b}</div>
      </div>`;
  }).join('');
}

function openUiScreenModal(idx) {
  if (!UI_DATA || !UI_DATA.screens[idx]) return;
  const s = UI_DATA.screens[idx];
  UI_MODAL_CUR = {
    title: `${s.name} (${s.id})`,
    url: s.primary_tex,
    w: s.primary_w || s.width || 176,
    h: s.primary_h || s.height || 166,
    slots: s.slots || [],
    textures: s.textures || [],
    javaCls: s.has_java_src ? s.id : '',
  };
  UI_ZOOM = UI_MODAL_CUR.w > 320 ? 1 : 2;
  _showUiModal();
}

function openUiTextureModal(id, url, w, h) {
  UI_MODAL_CUR = { title: id, url, w: w || 128, h: h || 128, slots: [], textures: [], javaCls: '' };
  UI_ZOOM = (w && w <= 64) ? 4 : ((w && w <= 260) ? 2 : 1);
  _showUiModal();
}

function _showUiModal() {
  const m = UI_MODAL_CUR;
  document.getElementById('uiDlgTitle').textContent = `🖥️ ${m.title}`;
  document.getElementById('uiDlgMeta').textContent = `${m.w}×${m.h}px` + (m.slots.length ? ` · ${m.slots.length} slots` : '');
  document.getElementById('uiSlotToggleWrap').style.display = m.slots.length ? 'inline-flex' : 'none';
  document.getElementById('uiJavaBtn').style.display = m.javaCls ? 'inline-block' : 'none';
  const strip = document.getElementById('uiTexStrip');
  if (m.textures.length > 1) {
    strip.innerHTML = m.textures.map(t =>
      `<button class="mini ${t.url===m.url?'primary':''}" onclick="switchUiModalTex('${esc(t.url)}',${t.width},${t.height})">${esc(t.id.split('/').pop())} (${t.width}×${t.height})</button>`
    ).join('');
  } else {
    strip.innerHTML = '';
  }
  renderUiStage();
  document.getElementById('uiDlg').showModal();
}

function switchUiModalTex(url, w, h) {
  if (!UI_MODAL_CUR) return;
  UI_MODAL_CUR.url = url; UI_MODAL_CUR.w = w || 176; UI_MODAL_CUR.h = h || 166;
  renderUiStage();
}
function setUiZoom(z) { UI_ZOOM = z; renderUiStage(); }
function openUiJava() {
  if (UI_MODAL_CUR && UI_MODAL_CUR.javaCls) {
    document.getElementById('uiDlg').close();
    openCodeInspector('java', 'class:' + UI_MODAL_CUR.javaCls);
  }
}

function renderUiStage() {
  const st = document.getElementById('uiStage');
  const m = UI_MODAL_CUR;
  if (!m || !m.url) {
    st.innerHTML = '<div class="empty">Screen này không có ảnh nền PNG riêng (dựng bằng code hoặc dùng khung vanilla).</div>';
    return;
  }
  const showSlots = m.slots.length && document.getElementById('uiShowSlots').checked;
  const dw = Math.round(m.w * UI_ZOOM), dh = Math.round(m.h * UI_ZOOM);
  const slotHtml = showSlots ? m.slots.map(sl =>
    `<div class="ui-slot-box" style="left:${sl.x * UI_ZOOM}px;top:${sl.y * UI_ZOOM}px;width:${18 * UI_ZOOM}px;height:${18 * UI_ZOOM}px" title="Slot (${sl.x}, ${sl.y})"></div>`
  ).join('') : '';
  st.innerHTML = `<img src="${esc(m.url)}" style="width:${dw}px;height:${dh}px">${slotHtml}`;
}

// ---------------------------------------------------------------------------
// Inline Rust / Java Source Inspector & All-Mods Overview
// ---------------------------------------------------------------------------
async function openCodeInspector(mode, target) {
  const dlg = document.getElementById('codeDlg');
  document.getElementById('codeTitle').textContent = `📄 Đang tải ${mode.toUpperCase()}: ${target}...`;
  document.getElementById('codeMeta').textContent = '';
  document.getElementById('codeBody').innerHTML = '<div class="empty">⏳ Đang đọc source...</div>';
  dlg.showModal();
  const modId = document.getElementById('modSelect').value;
  const res = await fetch(`/api/code?mod=${encodeURIComponent(modId)}&mode=${encodeURIComponent(mode)}&target=${encodeURIComponent(target)}`);
  const data = await res.json();
  if (!data.ok) {
    document.getElementById('codeTitle').textContent = '❌ Không mở được source';
    document.getElementById('codeBody').innerHTML = `<div class="empty">${esc(data.error)}</div>`;
    LAST_CODE_TEXT = '';
    return;
  }
  document.getElementById('codeTitle').textContent = `📄 ${data.title}`;
  document.getElementById('codeMeta').textContent = `Tổng ${data.total_lines} dòng` + (data.truncated ? ' (hiển thị 260 dòng đầu)' : '');
  LAST_CODE_TEXT = (data.lines || []).map(l => l.text).join('\n');
  document.getElementById('codeBody').innerHTML = (data.lines || []).map(l =>
    `<div class="cv-line ${l.hl ? 'hl' : ''}"><span class="cv-ln">${l.no}</span><span>${esc(l.text)}</span></div>`
  ).join('');
  const hl = document.querySelector('#codeBody .cv-line.hl');
  if (hl) hl.scrollIntoView({ block: 'center' });
}

function copyCodeViewer() {
  if (LAST_CODE_TEXT) copyText(LAST_CODE_TEXT, 'Đã copy đoạn code!');
}

async function openAllModsOverview() {
  const dlg = document.getElementById('allModsDlg');
  document.getElementById('ovStatus').textContent = '⏳ Đang quét nhanh tất cả các mod trong workspace...';
  document.getElementById('ovGrid').innerHTML = '';
  dlg.showModal();
  const res = await fetch('/api/overview');
  const data = await res.json();
  document.getElementById('ovStatus').textContent = `Quét xong ${data.mods.length} mod trong ${data.elapsed_sec}s — bấm vào bất kỳ mod nào để chuyển nhanh:`;
  document.getElementById('ovGrid').innerHTML = data.mods.map(m => {
    const col = (m.fail === 0 && m.score_pct >= 90) ? 'var(--pass)' : (m.score_pct >= 50 ? 'var(--warn)' : 'var(--fail)');
    return `
      <div class="ov-card" onclick="jumpToMod('${esc(m.id)}')">
        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px">
          <strong>${esc(m.display_name)}</strong>
          <strong style="color:${col};font-size:17px">${m.score_pct}%</strong>
        </div>
        <div class="bar" style="height:8px;margin-bottom:6px"><div class="bar-pass" style="width:${m.score_pct}%;background:${col}"></div></div>
        <div style="font-size:11.5px;color:var(--muted)">
          Phủ ${m.coverage_pct}% × Chuẩn ${m.quality_pct}% · <span style="color:var(--fail)">${m.fail} Đỏ</span> · <span style="color:var(--warn)">${m.warn} Vàng</span> · engine: ${esc(m.engines)}
        </div>
      </div>`;
  }).join('');
}

function jumpToMod(modId) {
  document.getElementById('allModsDlg').close();
  document.getElementById('modSelect').value = modId;
  CATALOG = null; UI_DATA = null; BATCH_SEL.clear();
  runScan();
}

// ---------------------------------------------------------------------------
// Auto-Fix & Single / Batch Port Modals
// ---------------------------------------------------------------------------
function openAutofixModal(preselectAction) {
  const dlg = document.getElementById('autofixDlg');
  document.getElementById('afActions').innerHTML = AF_DEFS.map(([k, lbl]) =>
    `<button class="mini ${preselectAction===k?'primary':''}" onclick="previewAutofix('${k}')">${lbl}</button>`
  ).join('');
  document.getElementById('afApplyBtn').style.display = 'none';
  dlg.showModal();
  if (preselectAction) previewAutofix(preselectAction);
}

async function previewAutofix(action) {
  CURRENT_AF_ACTION = action;
  const modId = document.getElementById('modSelect').value;
  document.getElementById('afStatus').textContent = '⏳ Đang chạy Dry-Run xem trước ' + action + '...';
  document.getElementById('afLog').textContent = '';
  document.getElementById('afApplyBtn').style.display = 'none';
  const res = await fetch('/api/autofix', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mod_id: modId, action, dry_run: true }),
  });
  const data = await res.json();
  if (!data.ok) { document.getElementById('afStatus').textContent = '❌ ' + (data.error || 'Lỗi'); return; }
  if (!data.count) {
    document.getElementById('afStatus').textContent = '✅ Không có mục nào cần sửa cho tác vụ này!';
    document.getElementById('afLog').textContent = '(Sạch sẽ)';
    return;
  }
  document.getElementById('afStatus').textContent = `👁 Dry-Run: sẽ cập nhật ${data.count} file (chưa ghi xuống ổ cứng):`;
  document.getElementById('afLog').textContent = data.changes.map(c => `• ${c.file}\n    → ${c.change}`).join('\n') + (data.truncated ? '\n... (còn thêm)' : '');
  document.getElementById('afApplyBtn').style.display = 'inline-block';
}

async function applyAutofixNow() {
  if (!CURRENT_AF_ACTION) return;
  const modId = document.getElementById('modSelect').value;
  const btn = document.getElementById('afApplyBtn');
  btn.disabled = true;
  try {
    const res = await fetch('/api/autofix', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ mod_id: modId, action: CURRENT_AF_ACTION, dry_run: false }),
    });
    const data = await res.json();
    if (!data.ok) { toast('Lỗi: ' + data.error); return; }
    document.getElementById('afStatus').textContent = `✅ Đã áp dụng thành công ${data.count} thay đổi! Đang quét lại...`;
    btn.style.display = 'none';
    toast(`Auto-Fix xong ${data.count} file!`);
    await runScan();
  } finally { btn.disabled = false; }
}

async function openPortModal(kind, targetId) {
  CURRENT_PORT = { batch: false, kind, targetId, rust: '' };
  const dlg = document.getElementById('portDlg');
  document.getElementById('portTitle').textContent = `⚡ Port nhanh ${kind}: ${targetId}`;
  document.getElementById('portStatus').textContent = '⏳ Đang phân tích assets, JSON & sinh code Rust...';
  document.getElementById('portFiles').textContent = '';
  document.getElementById('portRustWrap').style.display = 'none';
  document.getElementById('portBriefBtn').style.display = 'inline-block';
  document.getElementById('portBriefBtn').textContent = '🤖 Copy AI Port Brief (Java + Rust)';
  document.getElementById('portApplyBtn').style.display = 'inline-block';
  dlg.showModal();
  const modId = document.getElementById('modSelect').value;
  const res = await fetch('/api/port_item', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mod_id: modId, kind, target_id: targetId, dry_run: true }),
  });
  const data = await res.json();
  if (!data.ok) { document.getElementById('portStatus').textContent = '❌ ' + (data.error || 'Lỗi'); return; }
  document.getElementById('portStatus').textContent = `👁 Dry-Run: sẽ tạo/copy ${data.count} file JSON & Assets:`;
  document.getElementById('portFiles').textContent = data.changes.length ? data.changes.map(c => `• ${c.file} — ${c.change}`).join('\n') : '(Đã có sẵn JSON/assets)';
  if (data.rust_snippet) {
    CURRENT_PORT.rust = data.rust_snippet;
    document.getElementById('portRust').textContent = data.rust_snippet;
    document.getElementById('portRustWrap').style.display = 'block';
  }
}

async function openBatchPortModal() {
  const items = Array.from(BATCH_SEL.values());
  if (!items.length) return;
  CURRENT_PORT = { batch: true, items, rust: '' };
  const dlg = document.getElementById('portDlg');
  document.getElementById('portTitle').textContent = `⚡ Port Hàng Loạt (${items.length} mục đã chọn)`;
  document.getElementById('portStatus').textContent = '⏳ Đang chạy Dry-Run cho ' + items.length + ' mục...';
  document.getElementById('portFiles').textContent = '';
  document.getElementById('portRustWrap').style.display = 'none';
  document.getElementById('portBriefBtn').style.display = 'inline-block';
  document.getElementById('portBriefBtn').textContent = `🤖 Copy Batch AI Brief (${items.length} mục)`;
  document.getElementById('portApplyBtn').style.display = 'inline-block';
  dlg.showModal();
  const modId = document.getElementById('modSelect').value;
  const res = await fetch('/api/port_batch', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ mod_id: modId, items, dry_run: true }),
  });
  const data = await res.json();
  if (!data.ok) { document.getElementById('portStatus').textContent = '❌ ' + (data.error || 'Lỗi'); return; }
  document.getElementById('portStatus').textContent = `👁 Dry-Run Port Hàng Loạt: ${data.items_processed} mục → sẽ tạo/copy ${data.count} file JSON & Assets:`;
  document.getElementById('portFiles').textContent = data.changes.map(c => `• ${c.file} — ${c.change}`).join('\n') + (data.truncated ? '\n... (còn thêm)' : '');
  if (data.rust_snippet) {
    CURRENT_PORT.rust = data.rust_snippet;
    document.getElementById('portRust').textContent = data.rust_snippet;
    document.getElementById('portRustWrap').style.display = 'block';
  }
}

async function applyPortNow() {
  if (!CURRENT_PORT) return;
  const modId = document.getElementById('modSelect').value;
  const url = CURRENT_PORT.batch ? '/api/port_batch' : '/api/port_item';
  const payload = CURRENT_PORT.batch
    ? { mod_id: modId, items: CURRENT_PORT.items, dry_run: false }
    : { mod_id: modId, kind: CURRENT_PORT.kind, target_id: CURRENT_PORT.targetId, dry_run: false };
  const res = await fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
  const data = await res.json();
  if (!data.ok) { toast('Lỗi: ' + data.error); return; }
  document.getElementById('portStatus').textContent = `✅ Đã tạo & copy xong ${data.count} file!`;
  document.getElementById('portApplyBtn').style.display = 'none';
  BATCH_SEL.clear();
  CATALOG = null;
  toast(`Port xong ${data.count} file!`);
  await runScan();
}

function copyPortRust() { if (CURRENT_PORT && CURRENT_PORT.rust) copyText(CURRENT_PORT.rust, 'Đã copy Rust Pack Blueprint!'); }
async function copyPortBrief() {
  if (!CURRENT_PORT) return;
  if (CURRENT_PORT.batch) await copyBatchBriefNow(CURRENT_PORT.items);
  else await copyContentBrief(CURRENT_PORT.kind, CURRENT_PORT.targetId);
}

// Smart AI Briefs / Scaffold / SelfTest / Cargo
async function copyPrompt() {
  if (!REPORT) return;
  const res = await fetch('/api/prompt?mod=' + encodeURIComponent(document.getElementById('modSelect').value));
  copyText(await res.text(), 'Đã copy danh sách lỗi gửi AI!');
}
async function copyCheckBrief(checkId) {
  const modId = document.getElementById('modSelect').value;
  const res = await fetch(`/api/ai_brief?mod=${encodeURIComponent(modId)}&type=check&id=${encodeURIComponent(checkId)}`);
  copyText(await res.text(), 'Đã copy Fix Brief (kèm code Rust quanh dòng lỗi)!');
}
async function copyCategoryBrief() {
  const modId = document.getElementById('modSelect').value;
  const cat = (AUDIT_SUB && AUDIT_SUB !== 'all') ? AUDIT_SUB : (ACTIVE_TAB === 'logic' ? 'behaviors' : 'all');
  const res = await fetch(`/api/ai_brief?mod=${encodeURIComponent(modId)}&type=category&id=${encodeURIComponent(cat)}`);
  copyText(await res.text(), `Đã copy Fix Brief cho nhóm "${CAT_VI[cat] || cat}"!`);
}
async function copyContentBrief(kind, id) {
  const modId = document.getElementById('modSelect').value;
  const res = await fetch(`/api/ai_brief?mod=${encodeURIComponent(modId)}&type=${encodeURIComponent(kind)}&id=${encodeURIComponent(id)}`);
  copyText(await res.text(), `Đã copy AI Port Brief cho ${kind}:${id}!`);
}
async function runScaffold() {
  const javaPath = document.getElementById('scJava').value.trim();
  const modId = document.getElementById('scId').value.trim();
  const outDir = document.getElementById('scOut').value.trim() || ('horizon-mods/' + modId);
  const copyRes = document.getElementById('scCopyRes').checked;
  if (!javaPath || !modId) { toast('Hãy nhập đường dẫn và Mod ID!'); return; }
  document.getElementById('scResult').textContent = '⏳ Đang tạo khung 26.3...';
  const res = await fetch('/api/scaffold', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ java_path: javaPath, mod_id: modId, out_dir: outDir, copy_resources: copyRes }),
  });
  const data = await res.json();
  document.getElementById('scResult').textContent = data.error ? ('Lỗi: ' + data.error) : `✅ Đã tạo ${data.created_count} file (${data.source_mode}) tại ${outDir}!`;
}
async function runSelfTest() {
  const dlg = document.getElementById('selfTestDlg');
  document.getElementById('stSummary').textContent = '⏳ Đang chạy 52 bài kiểm thử (1 sạch + 51 kiểm chứng Shader/VFX/Live Game/Pack Gen/vi_vn/Snapshot/AI Parity/14-Pillar/3D)...';
  document.getElementById('stList').innerHTML = '';
  dlg.showModal();
  const res = await fetch('/api/selftest');
  const data = await res.json();
  document.getElementById('stSummary').innerHTML = data.ok
    ? `<span style="color:var(--pass)">✅ ĐẠT ${data.passed}/${data.total} trong ${data.elapsed_sec}s — Toàn bộ bộ quét, 3D Block/Mob & Auto-Fix chuẩn 100%!</span>`
    : `<span style="color:var(--fail)">❌ ĐẠT ${data.passed}/${data.total} trong ${data.elapsed_sec}s</span>`;
  document.getElementById('stList').innerHTML = (data.cases || []).map(c =>
    `<div style="padding:6px 8px;border-bottom:1px solid var(--border);display:flex;justify-content:space-between;gap:10px">
      <div><strong>${c.ok ? '✅' : '❌'} ${esc(c.name)}</strong><div style="color:var(--muted)">${esc(c.detail)}</div></div>
      <code>${esc(c.expected)}</code>
    </div>`
  ).join('');
}
async function runRust(preset) {
  document.getElementById('rustStatus').textContent = '⏳ Đang chạy ' + preset + '...';
  document.getElementById('rustOut').textContent = '';
  const res = await fetch('/api/rust_run', {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ preset }),
  });
  const data = await res.json();
  if (data.error) document.getElementById('rustStatus').textContent = '❌ Lỗi: ' + data.error;
  else {
    document.getElementById('rustStatus').innerHTML = data.exit_code === 0
      ? `<span style="color:var(--pass)">✅ ${esc(data.label)} — Exit 0 (${data.elapsed_sec}s)</span>`
      : `<span style="color:var(--fail)">❌ ${esc(data.label)} — Exit ${data.exit_code} (${data.elapsed_sec}s)</span>`;
    document.getElementById('rustOut').textContent = data.output || '(không có output)';
  }
}

// ===========================================================================
// MULTI-TEXTURE WEBGL1 3D BLOCK + ENTITY + ANIMATION + HITBOX VIEWER
// ===========================================================================
const M3D = {
  gl: null, prog: null, lineProg: null, vbo: null, lineVbo: null,
  texCache: {}, primaryTexUrl: '',
  model: null, curKind: 'entity', curId: '',
  boneMap: {}, hiddenBones: new Set(),
  animName: '', playing: true, animTime: 0, lastTs: 0, rafId: 0,
  yaw: 0.65, pitch: 0.32, dist: 45, targetY: 10, dragging: false, lastX: 0, lastY: 0,
  gridVerts: null,
};

function _mat4Ident() { return new Float32Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]); }
function _mat4Mul(a, b) {
  const o = new Float32Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    o[c*4+r] = a[0*4+r]*b[c*4+0] + a[1*4+r]*b[c*4+1] + a[2*4+r]*b[c*4+2] + a[3*4+r]*b[c*4+3];
  }
  return o;
}
function _mat4Trans(x, y, z) { const m = _mat4Ident(); m[12]=x; m[13]=y; m[14]=z; return m; }
function _mat4Scale(x, y, z) { const m = _mat4Ident(); m[0]=x; m[5]=y; m[10]=z; return m; }
function _mat4RotX(rad) { const c=Math.cos(rad), s=Math.sin(rad), m=_mat4Ident(); m[5]=c; m[6]=s; m[9]=-s; m[10]=c; return m; }
function _mat4RotY(rad) { const c=Math.cos(rad), s=Math.sin(rad), m=_mat4Ident(); m[0]=c; m[2]=-s; m[8]=s; m[10]=c; return m; }
function _mat4RotZ(rad) { const c=Math.cos(rad), s=Math.sin(rad), m=_mat4Ident(); m[0]=c; m[1]=s; m[4]=-s; m[5]=c; return m; }
function _mat4Persp(fov, aspect, near, far) {
  const f = 1 / Math.tan(fov / 2), nf = 1 / (near - far);
  return new Float32Array([f/aspect,0,0,0, 0,f,0,0, 0,0,(far+near)*nf,-1, 0,0,2*far*near*nf,0]);
}
function _mat4LookAt(eye, ctr) {
  let zx=eye[0]-ctr[0], zy=eye[1]-ctr[1], zz=eye[2]-ctr[2];
  let l = Math.hypot(zx,zy,zz)||1; zx/=l; zy/=l; zz/=l;
  let xx = zz, xy = 0, xz = -zx;
  l = Math.hypot(xx,xy,xz)||1; xx/=l; xz/=l;
  const yx = zy*xz - zz*xy, yy = zz*xx - zx*xz, yz = zx*xy - zy*xx;
  return new Float32Array([
    xx, yx, zx, 0,  xy, yy, zy, 0,  xz, yz, zz, 0,
    -(xx*eye[0]+xy*eye[1]+xz*eye[2]),
    -(yx*eye[0]+yy*eye[1]+yz*eye[2]),
    -(zx*eye[0]+zy*eye[1]+zz*eye[2]), 1
  ]);
}

function _initGL() {
  if (M3D.gl) return true;
  const canvas = document.getElementById('glCanvas');
  const gl = canvas.getContext('webgl', { antialias: true, alpha: true });
  if (!gl) { toast('Trình duyệt không hỗ trợ WebGL!'); return false; }
  const mk = (t, src) => { const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const vs = `
    attribute vec3 aPos; attribute vec3 aNorm; attribute vec2 aUv;
    uniform mat4 uMVP; uniform mat4 uModel;
    varying vec2 vUv; varying float vLight;
    void main() {
      gl_Position = uMVP * vec4(aPos, 1.0);
      vec3 tn = mat3(uModel) * aNorm;
      float nl = length(tn);
      vec3 n = nl > 1e-5 ? tn / nl : vec3(0.0, 1.0, 0.0);
      vec3 l1 = normalize(vec3(0.45, 0.85, 0.55));
      vec3 l2 = normalize(vec3(-0.5, 0.3, -0.6));
      float d1 = max(dot(n, l1), 0.0);
      float d2 = max(dot(n, l2), 0.0);
      float backBounce = 0.14 * abs(dot(n, l1));
      vLight = min(1.08, 0.44 + 0.44 * d1 + 0.15 * d2 + backBounce);
      vUv = aUv;
    }`;
  const fs = `
    precision mediump float;
    uniform sampler2D uTex; uniform float uUseTex; uniform vec3 uTint;
    varying vec2 vUv; varying float vLight;
    void main() {
      vec4 base = uUseTex > 0.5 ? texture2D(uTex, vUv) : vec4(uTint, 1.0);
      if (base.a < 0.1) discard;
      gl_FragColor = vec4(base.rgb * vLight, base.a);
    }`;
  const prog = gl.createProgram();
  gl.attachShader(prog, mk(gl.VERTEX_SHADER, vs));
  gl.attachShader(prog, mk(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(prog);

  const lvs = `attribute vec3 aPos; uniform mat4 uMVP; void main(){ gl_Position = uMVP * vec4(aPos, 1.0); }`;
  const lfs = `precision mediump float; uniform vec4 uCol; void main(){ gl_FragColor = uCol; }`;
  const lprog = gl.createProgram();
  gl.attachShader(lprog, mk(gl.VERTEX_SHADER, lvs));
  gl.attachShader(lprog, mk(gl.FRAGMENT_SHADER, lfs));
  gl.linkProgram(lprog);

  gl.enable(gl.DEPTH_TEST);
  M3D.gl = gl; M3D.prog = prog; M3D.lineProg = lprog;
  M3D.vbo = gl.createBuffer(); M3D.lineVbo = gl.createBuffer();

  // Build 3x3 block ground grid (16px spacing = 1 Minecraft block)
  const g = [];
  for (let i = -24; i <= 24; i += 8) {
    g.push(i, 0, -24,  i, 0, 24);
    g.push(-24, 0, i,  24, 0, i);
  }
  M3D.gridVerts = new Float32Array(g);

  canvas.addEventListener('mousedown', e => { M3D.dragging = true; M3D.lastX = e.clientX; M3D.lastY = e.clientY; });
  window.addEventListener('mouseup', () => { M3D.dragging = false; });
  window.addEventListener('mousemove', e => {
    if (!M3D.dragging) return;
    M3D.yaw += (e.clientX - M3D.lastX) * 0.012;
    M3D.pitch = Math.max(-1.35, Math.min(1.35, M3D.pitch + (e.clientY - M3D.lastY) * 0.012));
    M3D.lastX = e.clientX; M3D.lastY = e.clientY;
  });
  canvas.addEventListener('wheel', e => {
    e.preventDefault();
    M3D.dist = Math.max(12, Math.min(260, M3D.dist * (e.deltaY > 0 ? 1.1 : 0.91)));
  }, { passive: false });
  return true;
}

function _getOrLoadTex(url) {
  if (!url || !M3D.gl) return null;
  if (M3D.texCache[url]) return M3D.texCache[url];
  const gl = M3D.gl;
  const entry = { tex: gl.createTexture(), ready: false };
  M3D.texCache[url] = entry;
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.onload = () => {
    gl.bindTexture(gl.TEXTURE_2D, entry.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    entry.ready = true;
  };
  img.src = url;
  return entry;
}

function m3dLoadPrimaryTexture(url) {
  M3D.primaryTexUrl = url || '';
  if (url) _getOrLoadTex(url);
}

function _rotVec3(v, rxDeg, ryDeg, rzDeg) {
  const d2r = Math.PI / 180;
  let [x, y, z] = v;
  if (rxDeg) { const r = rxDeg * d2r, c = Math.cos(r), s = Math.sin(r); const ny = c*y - s*z, nz = s*y + c*z; y = ny; z = nz; }
  if (ryDeg) { const r = ryDeg * d2r, c = Math.cos(r), s = Math.sin(r); const nx = c*x + s*z, nz = -s*x + c*z; x = nx; z = nz; }
  if (rzDeg) { const r = rzDeg * d2r, c = Math.cos(r), s = Math.sin(r); const nx = c*x - s*y, ny = s*x + c*y; x = nx; y = ny; }
  return [x, y, z];
}

function _buildCubeBatches(c, piv, tw, th, batchMap, coordMode) {
  const inf = c.inflate || 0;
  const x0 = c.origin[0] - piv[0] - inf, x1 = c.origin[0] + c.size[0] - piv[0] + inf;
  const y0 = c.origin[1] - piv[1] - inf, y1 = c.origin[1] + c.size[1] - piv[1] + inf;
  const z0 = c.origin[2] - piv[2] - inf, z1 = c.origin[2] + c.size[2] - piv[2] + inf;
  const w = Math.abs(c.size[0]), h = Math.abs(c.size[1]), d = Math.abs(c.size[2]);
  const hasCRot = Array.isArray(c.rotation) && (c.rotation[0] || c.rotation[1] || c.rotation[2]);
  const cPivRel = hasCRot
    ? (Array.isArray(c.pivot) ? [c.pivot[0]-piv[0], c.pivot[1]-piv[1], c.pivot[2]-piv[2]] : [0, 0, 0])
    : null;
  const xformPt = (pt) => {
    if (!hasCRot) return pt;
    const rel = [pt[0]-cPivRel[0], pt[1]-cPivRel[1], pt[2]-cPivRel[2]];
    const r = _rotVec3(rel, c.rotation[0], c.rotation[1], c.rotation[2]);
    return [r[0]+cPivRel[0], r[1]+cPivRel[1], r[2]+cPivRel[2]];
  };
  const pushQuad = (texUrl, pts, norm, uvs) => {
    if (!batchMap[texUrl]) batchMap[texUrl] = [];
    const out = batchMap[texUrl];
    const fn = hasCRot ? _rotVec3(norm, c.rotation[0], c.rotation[1], c.rotation[2]) : norm;
    const xpts = pts.map(xformPt);
    for (const i of [0,1,2, 0,2,3]) {
      const p = xpts[i], uv = uvs[i];
      out.push(p[0], p[1], p[2], fn[0], fn[1], fn[2], uv[0], uv[1]);
    }
  };

  // Branch 1: Minecraft Block / 3D Item models (`elements` in 0..16 block space)
  if (coordMode === 'block' && c.faces) {
    const bFaces = [
      { k:'north', n:[0,0,-1], pts:[[x1,y1,z0],[x0,y1,z0],[x0,y0,z0],[x1,y0,z0]] },
      { k:'south', n:[0,0,1],  pts:[[x0,y1,z1],[x1,y1,z1],[x1,y0,z1],[x0,y0,z1]] },
      { k:'east',  n:[1,0,0],  pts:[[x1,y1,z1],[x1,y1,z0],[x1,y0,z0],[x1,y0,z1]] },
      { k:'west',  n:[-1,0,0], pts:[[x0,y1,z0],[x0,y1,z1],[x0,y0,z1],[x0,y0,z0]] },
      { k:'up',    n:[0,1,0],  pts:[[x0,y1,z0],[x1,y1,z0],[x1,y1,z1],[x0,y1,z1]] },
      { k:'down',  n:[0,-1,0], pts:[[x0,y0,z1],[x1,y0,z1],[x1,y0,z0],[x0,y0,z0]] },
    ];
    for (const f of bFaces) {
      const fd = c.faces[f.k];
      if (!fd) continue;
      const rect = fd.uv;
      const uA = rect[0]/tw, vA = rect[1]/th, uB = rect[2]/tw, vB = rect[3]/th;
      const uvs = [[uA,vA],[uB,vA],[uB,vB],[uA,vB]];
      const steps = ((Math.round((fd.rot || 0) / 90) % 4) + 4) % 4;
      for (let s = 0; s < steps; s++) uvs.unshift(uvs.pop());
      const texUrl = fd.tex_url !== undefined ? (fd.tex_url || '') : '__PRIMARY__';
      pushQuad(texUrl, f.pts, f.n, uvs);
    }
    return;
  }

  // Exact Horizon `astemir.rs::add_per_face_box` & `citadel.rs::add_box` corners in Blockbench Y-up space
  // (`(x_b, y_b, z_b) = (-x_mojang, -y_mojang, +z_mojang)`).
  // For Citadel/Box-UV mirror, swapping `x0`/`x1` mirrors `lo[0]`/`hi[0]` bit-for-bit identically to Mojang `Cube`!
  const doMirror = Boolean(c.mirror && !c.faces);
  const mx0 = doMirror ? x1 : x0, mx1 = doMirror ? x0 : x1;
  const C = [
    [mx1, y1, z0], // 0 -> Mojang (lo_x, lo_y, lo_z)
    [mx0, y1, z0], // 1 -> Mojang (hi_x, lo_y, lo_z)
    [mx0, y0, z0], // 2 -> Mojang (hi_x, hi_y, lo_z)
    [mx1, y0, z0], // 3 -> Mojang (lo_x, hi_y, lo_z)
    [mx1, y1, z1], // 4 -> Mojang (lo_x, lo_y, hi_z)
    [mx0, y1, z1], // 5 -> Mojang (hi_x, lo_y, hi_z)
    [mx0, y0, z1], // 6 -> Mojang (hi_x, hi_y, hi_z)
    [mx1, y0, z1], // 7 -> Mojang (lo_x, hi_y, hi_z)
  ];
  // Exact FACES table from `citadel.rs:693-700` & `astemir.rs:1257-1265` mapped to Y-up Blockbench space
  const hFaces = [
    { k:'up',    idx:0, n:[ 0,  1,  0], ci:[5, 4, 0, 1] },
    { k:'down',  idx:1, n:[ 0, -1,  0], ci:[2, 3, 7, 6] },
    { k:'east',  idx:2, n:[ 1,  0,  0], ci:[0, 4, 7, 3] },
    { k:'north', idx:3, n:[ 0,  0, -1], ci:[1, 0, 3, 2] },
    { k:'west',  idx:4, n:[-1,  0,  0], ci:[5, 1, 2, 6] },
    { k:'south', idx:5, n:[ 0,  0,  1], ci:[4, 5, 6, 7] },
  ];

  // Branch 2: AstemirLib / GeckoLib per-face UVs (`astemir.rs:1265-1288`)
  if (c.faces) {
    for (const f of hFaces) {
      const fd = c.faces[f.k];
      if (!fd) continue;
      const [u1, v1, u2, v2] = fd.uv;
      // Exact `astemir.rs:1272-1278` UV corner order + rotate_right(steps)
      const uvs = f.idx < 2
        ? [[u1/tw, v2/th], [u2/tw, v2/th], [u2/tw, v1/th], [u1/tw, v1/th]]
        : [[u2/tw, v1/th], [u1/tw, v1/th], [u1/tw, v2/th], [u2/tw, v2/th]];
      const steps = ((Math.round((fd.rot || 0) / 90) % 4) + 4) % 4;
      for (let s = 0; s < steps; s++) uvs.unshift(uvs.pop());
      const texUrl = fd.tex_url !== undefined ? (fd.tex_url || '') : '__PRIMARY__';
      pushQuad(texUrl, f.ci.map(i => C[i]), f.n, uvs);
    }
    return;
  }

  // Branch 3: Citadel / Mojang Box-UV (`citadel.rs:713-775`)
  const boxUv = c.uv || [0, 0];
  const u0 = boxUv[0], v0 = boxUv[1];
  const bu1 = u0 + d, bu2 = u0 + d + w, bu3 = u0 + d + 2*w, bu4 = u0 + 2*d + w, bu5 = u0 + 2*(d + w);
  const bv1 = v0 + d, bv2 = v0 + d + h;
  const boxRects = [
    [bu1, v0,  bu2, bv1], // 0: up
    [bu2, bv1, bu3, v0 ], // 1: down (V-flipped per Mojang box_rects!)
    [u0,  bv1, bu1, bv2], // 2: east (+X in Blockbench = Mojang -X)
    [bu1, bv1, bu2, bv2], // 3: north (-Z)
    [bu2, bv1, bu4, bv2], // 4: west (-X in Blockbench = Mojang +X)
    [bu4, bv1, bu5, bv2], // 5: south (+Z)
  ];
  for (const f of hFaces) {
    const [u1, v1, u2, v2] = boxRects[f.idx];
    const uvs = [[u2/tw, v1/th], [u1/tw, v1/th], [u1/tw, v2/th], [u2/tw, v2/th]];
    const norm = doMirror ? [-f.n[0], f.n[1], f.n[2]] : f.n;
    pushQuad('__PRIMARY__', f.ci.map(i => C[i]), norm, uvs);
  }
}

function _buildBoxWire(wPx, hPx) {
  const hw = wPx * 0.5;
  const p = [
    [-hw,0,-hw],[hw,0,-hw],[hw,0,hw],[-hw,0,hw],
    [-hw,hPx,-hw],[hw,hPx,-hw],[hw,hPx,hw],[-hw,hPx,hw],
  ];
  const edges = [[0,1],[1,2],[2,3],[3,0],[4,5],[5,6],[6,7],[7,4],[0,4],[1,5],[2,6],[3,7]];
  const out = [];
  for (const [a,b] of edges) out.push(...p[a], ...p[b]);
  return new Float32Array(out);
}

// Safe lightweight Molang expression evaluator (degrees for sin/cos, query.anim_time = t, zero NaN!)
const _MOLANG_FN_CACHE = {};
function _evalMolang(val, t, fallback = 0) {
  if (typeof val === 'number') return Number.isFinite(val) ? val : fallback;
  if (typeof val !== 'string') return fallback;
  let expr = val.trim();
  if (!expr) return fallback;
  const asNum = Number(expr);
  if (Number.isFinite(asNum)) return asNum;
  let fn = _MOLANG_FN_CACHE[expr];
  if (fn === undefined) {
    try {
      let js = expr
        .replace(/\b(?:query|q)\.anim_time\b/gi, 't')
        .replace(/\banim_time\b/gi, 't')
        .replace(/\b(?:query|q|v|variable)\.[a-zA-Z0-9_]+\b/gi, '0')
        .replace(/\bmath\.sin\s*\(/gi, '_sin(')
        .replace(/\bmath\.cos\s*\(/gi, '_cos(')
        .replace(/\bmath\.abs\s*\(/gi, 'Math.abs(')
        .replace(/\bmath\.min\s*\(/gi, 'Math.min(')
        .replace(/\bmath\.max\s*\(/gi, 'Math.max(')
        .replace(/\bmath\.pow\s*\(/gi, 'Math.pow(')
        .replace(/\bmath\.sqrt\s*\(/gi, 'Math.sqrt(')
        .replace(/\bmath\.clamp\s*\(/gi, '_clamp(')
        .replace(/\bmath\.pi\b/gi, 'Math.PI');
      if (!/^[0-9a-zA-Z_.,+\-*/() \t?:<>!]+$/.test(js)) { _MOLANG_FN_CACHE[expr] = null; return fallback; }
      fn = new Function('t', '_sin', '_cos', '_clamp', `return (${js});`);
      _MOLANG_FN_CACHE[expr] = fn;
    } catch { _MOLANG_FN_CACHE[expr] = null; return fallback; }
  }
  if (!fn) return fallback;
  try {
    const res = fn(t, d => Math.sin(d * Math.PI / 180), d => Math.cos(d * Math.PI / 180), (v, lo, hi) => Math.max(lo, Math.min(hi, v)));
    return Number.isFinite(res) ? res : fallback;
  } catch { return fallback; }
}

function _evalVec3(arr, t, fb = 0) {
  if (!Array.isArray(arr) || arr.length < 3) return [fb, fb, fb];
  return [_evalMolang(arr[0], t, fb), _evalMolang(arr[1], t, fb), _evalMolang(arr[2], t, fb)];
}

function _kfPre(kf, t, fb) { return _evalVec3(kf.pre || kf.value, t, fb); }
function _kfPost(kf, t, fb) { return _evalVec3(kf.value, t, fb); }

function _sampleTrack(kfs, t, fb = 0) {
  if (!Array.isArray(kfs) || !kfs.length) return null;
  const last = kfs.length - 1;
  if (kfs.length === 1) return _kfPost(kfs[0], t, fb);
  if (t < kfs[0].time) return _kfPre(kfs[0], t, fb);
  if (t >= kfs[last].time) return _kfPost(kfs[last], t, fb);
  let idx = 0;
  for (let i = 0; i < last; i++) {
    if (t >= kfs[i].time && t <= kfs[i + 1].time) { idx = i; break; }
  }
  const prev = kfs[idx], next = kfs[Math.min(last, idx + 1)];
  if (prev.interp === 'step') return _kfPost(prev, t, fb);
  const dt = next.time - prev.time;
  if (dt <= 1e-6) return _kfPost(next, t, fb);
  const a = Math.max(0, Math.min(1, (t - prev.time) / dt));
  const p1 = _kfPost(prev, t, fb), p2 = _kfPre(next, t, fb);
  if (prev.interp === 'catmullrom' || next.interp === 'catmullrom') {
    const p0 = _kfPost(kfs[Math.max(0, idx - 1)], t, fb);
    const p3 = _kfPre(kfs[Math.min(last, idx + 2)], t, fb);
    const a2 = a * a, a3 = a2 * a;
    return [0, 1, 2].map(c =>
      0.5 * ((2 * p1[c]) + (-p0[c] + p2[c]) * a + (2 * p0[c] - 5 * p1[c] + 4 * p2[c] - p3[c]) * a2 + (-p0[c] + 3 * p1[c] - 3 * p2[c] + p3[c]) * a3)
    );
  }
  return [p1[0] + (p2[0] - p1[0]) * a, p1[1] + (p2[1] - p1[1]) * a, p1[2] + (p2[2] - p1[2]) * a];
}

function _sampleShowing(kfs, t) {
  if (!Array.isArray(kfs) || !kfs.length || t < kfs[0].time) return null;
  let idx = 0;
  for (let i = 0; i < kfs.length; i++) {
    if (kfs[i].time <= t) idx = i;
    else break;
  }
  return _evalMolang(kfs[idx].value, t, 1) > 0.5;
}

function _drawLines(vp, verts, col) {
  const gl = M3D.gl, lp = M3D.lineProg;
  gl.useProgram(lp);
  gl.uniformMatrix4fv(gl.getUniformLocation(lp, 'uMVP'), false, vp);
  gl.uniform4fv(gl.getUniformLocation(lp, 'uCol'), col);
  gl.bindBuffer(gl.ARRAY_BUFFER, M3D.lineVbo);
  gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STREAM_DRAW);
  const loc = gl.getAttribLocation(lp, 'aPos');
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 12, 0);
  gl.drawArrays(gl.LINES, 0, verts.length / 3);
}

function _renderFrame(ts) {
  const dlg = document.getElementById('model3dDlg');
  if (!dlg.open || !M3D.model || !M3D.gl) { M3D.rafId = 0; return; }
  const dt = M3D.lastTs ? Math.min(0.1, (ts - M3D.lastTs) / 1000) : 0;
  M3D.lastTs = ts;

  const anims = (M3D.model && M3D.model.animations) || {};
  const anim = M3D.animName ? anims[M3D.animName] : null;
  const pAnim = M3D.playerAnimName ? anims[M3D.playerAnimName] : null;
  const aLen = Math.max(
    anim ? (Number(anim.length) || 0) : 0,
    pAnim ? (Number(pAnim.length) || 0) : 0
  );
  if (aLen > 0 && M3D.playing) {
    M3D.animTime = (M3D.animTime + dt) % aLen;
    document.getElementById('m3dScrub').value = Math.round(100 * M3D.animTime / aLen);
    document.getElementById('m3dTimeLbl').textContent = `${M3D.animTime.toFixed(2)}s (${Math.round(M3D.animTime*20)}t/${Math.round(aLen*20)}t)`;
  }
  if (document.getElementById('m3dAutoRot').checked && !M3D.dragging) M3D.yaw += dt * 0.48;

  const gl = M3D.gl, prog = M3D.prog;
  gl.viewport(0, 0, gl.canvas.width, gl.canvas.height);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

  const eye = [
    Math.sin(M3D.yaw) * Math.cos(M3D.pitch) * M3D.dist,
    M3D.targetY + Math.sin(M3D.pitch) * M3D.dist,
    Math.cos(M3D.yaw) * Math.cos(M3D.pitch) * M3D.dist,
  ];
  const vp = _mat4Mul(_mat4Persp(0.72, gl.canvas.width / gl.canvas.height, 0.5, 650), _mat4LookAt(eye, [0, M3D.targetY, 0]));

  // Optional 16x16 Ground Grid & Java Hitbox wireframe
  if (document.getElementById('m3dShowGrid').checked && M3D.gridVerts) {
    _drawLines(vp, M3D.gridVerts, [0.32, 0.45, 0.68, 0.42]);
  }
  if (document.getElementById('m3dShowHitbox').checked && M3D.model._hitboxVerts) {
    _drawLines(vp, M3D.model._hitboxVerts, [0.22, 0.85, 0.98, 0.95]);
  }

  gl.useProgram(prog);
  const deg2rad = Math.PI / 180;
  const worldMats = {}, hiddenCache = {};

  function getBoneState(bname) {
    if (worldMats[bname]) return { mat: worldMats[bname], hidden: hiddenCache[bname] };
    const b = M3D.boneMap[bname];
    if (!b) return { mat: _mat4Ident(), hidden: false };
    let pMat = _mat4Ident(), pPiv = [0, 0, 0], pHid = false;
    if (b.parent && M3D.boneMap[b.parent]) {
      const ps = getBoneState(b.parent);
      pMat = ps.mat; pHid = ps.hidden; pPiv = M3D.boneMap[b.parent].pivot;
    }
    let hid = pHid || M3D.hiddenBones.has(b.name);
    let rx = Number(b.rotation[0]) || 0, ry = Number(b.rotation[1]) || 0, rz = Number(b.rotation[2]) || 0;
    const bsc = Array.isArray(b.scale) && b.scale.length >= 3 ? b.scale : [1, 1, 1];
    let dx = 0, dy = 0, dz = 0, sx = Number(bsc[0]) || 1, sy = Number(bsc[1]) || 1, sz = Number(bsc[2]) || 1;
    if (anim && anim.bones && anim.bones[b.name]) {
      const tr = anim.bones[b.name];
      const sh = _sampleShowing(tr.showing, M3D.animTime);
      if (sh === false) hid = true;
      const ar = _sampleTrack(tr.rotation, M3D.animTime, 0);
      const ap = _sampleTrack(tr.position, M3D.animTime, 0);
      const as = _sampleTrack(tr.scale, M3D.animTime, 1);
      if (ar) { rx += ar[0]; ry += ar[1]; rz += ar[2]; }
      if (ap) { dx += ap[0]; dy += ap[1]; dz += ap[2]; }
      if (as) {
        if (Math.abs(as[0]) < 0.001 && Math.abs(as[1]) < 0.001 && Math.abs(as[2]) < 0.001) {
          hid = true;
        }
        sx *= Math.max(0.001, Math.abs(as[0]));
        sy *= Math.max(0.001, Math.abs(as[1]));
        sz *= Math.max(0.001, Math.abs(as[2]));
      }
    }
    let local = _mat4Trans(b.pivot[0] - pPiv[0] + dx, b.pivot[1] - pPiv[1] + dy, b.pivot[2] - pPiv[2] + dz);
    // Exact Blockbench right-handed Y-up Euler order: Rz(+rz) * Ry(+ry) * Rx(+rx)
    if (rz) local = _mat4Mul(local, _mat4RotZ(rz * deg2rad));
    if (ry) local = _mat4Mul(local, _mat4RotY(ry * deg2rad));
    if (rx) local = _mat4Mul(local, _mat4RotX(rx * deg2rad));
    if (sx !== 1 || sy !== 1 || sz !== 1) local = _mat4Mul(local, _mat4Scale(sx, sy, sz));
    const mat = _mat4Mul(pMat, local);
    worldMats[bname] = mat; hiddenCache[bname] = hid;
    return { mat, hidden: hid };
  }

  const locPos = gl.getAttribLocation(prog, 'aPos');
  const locNorm = gl.getAttribLocation(prog, 'aNorm');
  const locUv = gl.getAttribLocation(prog, 'aUv');
  const uMVP = gl.getUniformLocation(prog, 'uMVP');
  const uModel = gl.getUniformLocation(prog, 'uModel');
  const uUseTex = gl.getUniformLocation(prog, 'uUseTex');
  const uTint = gl.getUniformLocation(prog, 'uTint');

  gl.activeTexture(gl.TEXTURE0);
  gl.uniform3f(uTint, 0.52, 0.72, 0.88);
  gl.bindBuffer(gl.ARRAY_BUFFER, M3D.vbo);
  gl.enableVertexAttribArray(locPos);
  gl.enableVertexAttribArray(locNorm);
  gl.enableVertexAttribArray(locUv);

  const showPlayer = document.getElementById('m3dShowPlayer') && document.getElementById('m3dShowPlayer').checked;
  let rightArmMat = null;
  const playerBoneDelta = {};
  if (showPlayer) {
    if (!M3D._playerParts) {
      const specs = [
        { name: 'head', animKey: 'head', orig: [-4, 24, -4], size: [8, 8, 8], piv: [0, 24, 0], tint: [0.84, 0.64, 0.50] },
        { name: 'body', animKey: 'waist', orig: [-4, 12, -2], size: [8, 12, 4], piv: [0, 24, 0], tint: [0.16, 0.56, 0.64] },
        { name: 'right_arm', animKey: 'rightArm', orig: [-8, 12, -2], size: [4, 12, 4], piv: [-5, 22, 0], tint: [0.78, 0.58, 0.45] },
        { name: 'left_arm', animKey: 'leftArm', orig: [4, 12, -2], size: [4, 12, 4], piv: [5, 22, 0], tint: [0.78, 0.58, 0.45] },
        { name: 'right_leg', animKey: 'rightLeg', orig: [-4, 0, -2], size: [4, 12, 4], piv: [-2, 12, 0], tint: [0.24, 0.28, 0.56] },
        { name: 'left_leg', animKey: 'leftLeg', orig: [0, 0, -2], size: [4, 12, 4], piv: [2, 12, 0], tint: [0.24, 0.28, 0.56] },
      ];
      M3D._playerParts = specs.map(sp => {
        const bm = {};
        _buildCubeBatches({ origin: sp.orig, size: sp.size, uv: [0, 0], inflate: 0, mirror: false, rotation: [0, 0, 0] }, sp.piv, 64, 64, bm, 'blockbench');
        const arr = Object.values(bm)[0] || [];
        return { ...sp, verts: new Float32Array(arr) };
      });
    }
    gl.uniform1f(uUseTex, 0.0);
    for (const pp of M3D._playerParts) {
      let pm = _mat4Trans(pp.piv[0], pp.piv[1], pp.piv[2]);
      const pSrc = pAnim || anim;
      const pT = pSrc && pSrc.length ? (M3D.animTime % (Number(pSrc.length) || 1.0)) : M3D.animTime;
      const tr = pSrc && pSrc.bones ? pSrc.bones[pp.animKey] : null;
      if (tr) {
        const ap = _sampleTrack(tr.position, pT, 0);
        const ar = _sampleTrack(tr.rotation, pT, 0);
        if (ap) pm = _mat4Mul(pm, _mat4Trans(ap[0], ap[1], ap[2]));
        if (ar) {
          if (ar[2]) pm = _mat4Mul(pm, _mat4RotZ(ar[2] * deg2rad));
          if (ar[1]) pm = _mat4Mul(pm, _mat4RotY(ar[1] * deg2rad));
          if (ar[0]) pm = _mat4Mul(pm, _mat4RotX(ar[0] * deg2rad));
        }
      }
      if (pp.name === 'right_arm') rightArmMat = pm;
      playerBoneDelta[pp.name] = _mat4Mul(pm, _mat4Trans(-pp.piv[0], -pp.piv[1], -pp.piv[2]));
      gl.uniform3f(uTint, pp.tint[0], pp.tint[1], pp.tint[2]);
      gl.uniformMatrix4fv(uModel, false, pm);
      gl.uniformMatrix4fv(uMVP, false, _mat4Mul(vp, pm));
      gl.bufferData(gl.ARRAY_BUFFER, pp.verts, gl.STREAM_DRAW);
      gl.vertexAttribPointer(locPos, 3, gl.FLOAT, false, 32, 0);
      gl.vertexAttribPointer(locNorm, 3, gl.FLOAT, false, 32, 12);
      gl.vertexAttribPointer(locUv, 2, gl.FLOAT, false, 32, 24);
      gl.drawArrays(gl.TRIANGLES, 0, pp.verts.length / 8);
    }
    gl.uniform3f(uTint, 0.52, 0.72, 0.88);
  }

  let gearRootXform = null;
  if (showPlayer) {
    const fmtLow = (M3D.model.format || '').toLowerCase();
    const isDualAttach = !!(M3D.boneMap['root_main_hand'] || M3D.boneMap['off_hand_theri_claws']);
    if (fmtLow.startsWith('attachable') && rightArmMat && !isDualAttach) {
      let anchorBone = M3D.model.bones.find(b => b._batches && b._batches.length && !M3D.hiddenBones.has(b.name));
      // Hold clips with -90° / 270° X on root (bows/scythe/mace) expect a +90° upright arm-item frame.
      let needsUpright = false;
      if (!pAnim && anim && anim.bones) {
        for (const bv of Object.values(anim.bones)) {
          const r0 = bv && bv.rotation && bv.rotation[0] && bv.rotation[0].value;
          if (Array.isArray(r0) && (Math.abs(Math.abs(Number(r0[0])) - 90) < 15 || Math.abs(Number(r0[0]) - 270) < 15)) {
            needsUpright = true;
            break;
          }
        }
      }
      const handRot = needsUpright ? _mat4RotX(90 * deg2rad) : _mat4Ident();
      if (anchorBone) {
        const ast = getBoneState(anchorBone.name);
        const ax = ast.mat[12] || 0, ay = ast.mat[13] || 0, az = ast.mat[14] || 0;
        gearRootXform = _mat4Mul(rightArmMat, _mat4Mul(_mat4Trans(-1, -9, 0), _mat4Mul(handRot, _mat4Trans(-ax, -ay, -az))));
      } else {
        gearRootXform = _mat4Mul(rightArmMat, _mat4Mul(_mat4Trans(-1, -9, 0), handRot));
      }
    }
  }

  const fmtLowAll = (M3D.model.format || '').toLowerCase();
  const isBodyWearable = showPlayer && !gearRootXform && /^(mojang-layer|wearable-mesh|armor)/i.test(fmtLowAll);
  const _matchPlayerSlot = (bObj) => {
    const bn = typeof bObj === 'string' ? bObj : (bObj && bObj.name);
    const px = (bObj && Array.isArray(bObj.pivot)) ? Number(bObj.pivot[0] || 0) : 0;
    const low = String(bn || '').toLowerCase();
    if (low.includes('leg') || low.includes('foot') || low.includes('feet') || low.includes('boot')) {
      if (px <= -0.5) return 'right_leg';
      if (px >= 0.5) return 'left_leg';
      return low.includes('right') ? 'right_leg' : 'left_leg';
    }
    if (low.includes('arm') || low.includes('artifact') || low.includes('hand') || low.includes('piston')) {
      if (px <= -1.0) return 'right_arm';
      if (px >= 1.0) return 'left_arm';
      return low.includes('right') ? 'right_arm' : 'left_arm';
    }
    if (low.includes('head') || low.includes('hat') || low.includes('mask') || low.includes('glass') || low.includes('snorkel')) return 'head';
    if (low.includes('body') || low.includes('cloak') || low.includes('belt') || low.includes('wing') || low.includes('mantle') || low.includes('shell') || low.includes('tail') || low.includes('lower_back')) return 'body';
    return null;
  };
  for (const b of M3D.model.bones) {
    if (!b._batches || !b._batches.length) continue;
    const st = getBoneState(b.name);
    if (st.hidden) continue;
    let finalMat = gearRootXform ? _mat4Mul(gearRootXform, st.mat) : st.mat;
    if (isBodyWearable) {
      const slot = _matchPlayerSlot(b);
      if (slot && playerBoneDelta[slot]) finalMat = _mat4Mul(playerBoneDelta[slot], finalMat);
    }
    gl.uniformMatrix4fv(uModel, false, finalMat);
    gl.uniformMatrix4fv(uMVP, false, _mat4Mul(vp, finalMat));
    for (const bat of b._batches) {
      const actualUrl = bat.texUrl === '__PRIMARY__' ? M3D.primaryTexUrl : bat.texUrl;
      const tEnt = actualUrl ? _getOrLoadTex(actualUrl) : null;
      if (tEnt && tEnt.ready) {
        gl.bindTexture(gl.TEXTURE_2D, tEnt.tex);
        gl.uniform1f(uUseTex, 1.0);
      } else {
        gl.uniform1f(uUseTex, 0.0);
      }
      gl.bufferData(gl.ARRAY_BUFFER, bat.verts, gl.STREAM_DRAW);
      gl.vertexAttribPointer(locPos, 3, gl.FLOAT, false, 32, 0);
      gl.vertexAttribPointer(locNorm, 3, gl.FLOAT, false, 32, 12);
      gl.vertexAttribPointer(locUv, 2, gl.FLOAT, false, 32, 24);
      gl.drawArrays(gl.TRIANGLES, 0, bat.verts.length / 8);
    }
  }
  M3D.rafId = requestAnimationFrame(_renderFrame);
}

async function openModel3d(targetId, kind = 'entity', variant = '') {
  if (!_initGL()) return;
  M3D.curId = targetId; M3D.curKind = kind;
  const dlg = document.getElementById('model3dDlg');
  document.getElementById('m3dTitle').textContent = `🎲 Đang tải 3D (${kind}): ${targetId}...`;
  document.getElementById('m3dBadge').textContent = '';
  document.getElementById('m3dCopyRustBtn').style.display = 'none';
  if (!dlg.open) dlg.showModal();

  const modId = document.getElementById('modSelect').value;
  const q = new URLSearchParams({ mod: modId, kind, entity: targetId });
  if (variant) q.set('variant', variant);
  const res = await fetch('/api/model3d?' + q.toString());
  const data = await res.json();
  if (!data.ok || !data.model) {
    toast(data.error || `Chưa có model 3D cho ${kind}:${targetId}`);
    if (!M3D.model) dlg.close();
    return;
  }
  const mdl = data.model;
  M3D.model = mdl;
  M3D.boneMap = {};
  M3D.hiddenBones = new Set();
  M3D.primaryTexUrl = mdl.texture_url || '';
  if (mdl.hitbox && mdl.hitbox.length === 2) {
    mdl._hitboxVerts = _buildBoxWire(mdl.hitbox[0] * 16, mdl.hitbox[1] * 16);
    document.getElementById('m3dHitboxWrap').style.display = 'flex';
  } else {
    mdl._hitboxVerts = null;
    document.getElementById('m3dHitboxWrap').style.display = 'none';
  }

  const defHiddenSet = new Set(mdl.default_hidden_bones || []);
  for (const hname of defHiddenSet) M3D.hiddenBones.add(hname);

  const equipWrap = document.getElementById('m3dEquipWrap');
  const equipChk = document.getElementById('m3dShowEquip');
  if (defHiddenSet.size > 0) {
    equipWrap.style.display = 'flex';
    equipChk.checked = false;
  } else {
    equipWrap.style.display = 'none';
  }
  const pWrap = document.getElementById('m3dPlayerWrap');
  const pChk = document.getElementById('m3dShowPlayer');
  const isGear = M3D.curKind !== 'entity' && /^(attachable|mojang-layer|wearable-mesh|armor)/i.test(mdl.format || '');
  if (mdl.coord_mode !== 'block') {
    pWrap.style.display = 'flex';
    pChk.checked = isGear;
  } else {
    pWrap.style.display = 'none';
    pChk.checked = false;
  }

  let minY = 999, maxY = -999, maxR = 10;
  let allMinY = 999, allMaxY = -999, allMaxR = 10;
  for (const b of mdl.bones) {
    M3D.boneMap[b.name] = b;
    if (b.visible === false) M3D.hiddenBones.add(b.name);
    const isDefHid = M3D.hiddenBones.has(b.name);
    const batchMap = {};
    for (const c of (b.cubes || [])) {
      if (c.visible === false) continue;
      _buildCubeBatches(c, b.pivot, mdl.tex_w || 64, mdl.tex_h || 64, batchMap, mdl.coord_mode || 'blockbench');
      const cy0 = c.origin[1], cy1 = c.origin[1] + c.size[1];
      const cr = Math.max(Math.hypot(c.origin[0], c.origin[2]), Math.hypot(c.origin[0]+c.size[0], c.origin[2]+c.size[2]));
      allMinY = Math.min(allMinY, cy0); allMaxY = Math.max(allMaxY, cy1); allMaxR = Math.max(allMaxR, cr);
      if (!isDefHid) {
        minY = Math.min(minY, cy0); maxY = Math.max(maxY, cy1); maxR = Math.max(maxR, cr);
      }
    }
    b._batches = Object.entries(batchMap).map(([texUrl, arr]) => {
      if (texUrl && texUrl !== '__PRIMARY__') _getOrLoadTex(texUrl);
      return { texUrl, verts: new Float32Array(arr) };
    });
  }
  if (minY >= maxY) { minY = allMinY; maxY = allMaxY; maxR = allMaxR; }
  if (isGear) {
    M3D.targetY = 16;
    M3D.dist = 46;
  } else {
    M3D.targetY = (minY < maxY) ? (minY + maxY) * 0.5 : 8;
    M3D.dist = Math.max(24, Math.min(180, Math.max(maxY - minY, maxR * 2) * 1.75));
  }
  if (!variant) { M3D.yaw = Math.PI + 0.45; M3D.pitch = 0.28; }

  document.getElementById('m3dTitle').textContent = `🎲 3D (${kind}): ${targetId}`;
  document.getElementById('m3dBadge').textContent = `${mdl.format} · ${mdl.tex_w||64}×${mdl.tex_h||64} · ${mdl.bones.length} parts` + (mdl.hitbox ? ` · Hitbox ${mdl.hitbox[0]}×${mdl.hitbox[1]}` : '');
  document.getElementById('m3dCopyRustBtn').style.display = mdl.rust_code ? 'inline-block' : 'none';

  // Entity model forms (Adult / Baby / Variant) OR Blockstate variants dropdown
  const vBox = document.getElementById('m3dVarBox');
  const vars = mdl.variants || [];
  if (vars.length > 1) {
    vBox.style.display = 'block';
    document.getElementById('m3dVarTitle').textContent = (mdl.coord_mode === 'block')
      ? '🧩 Biến thể Blockstate'
      : '🧬 Dạng Model (Con lớn / Con non)';
    const vSel = document.getElementById('m3dVarSel');
    vSel.innerHTML = vars.map(v => `<option value="${esc(v.key)}" ${v.key===mdl.active_variant?'selected':''}>${esc(v.label)}</option>`).join('');
  } else {
    vBox.style.display = 'none';
  }

  // Textures dropdown (for single-texture entity models)
  const tc = mdl.texture_candidates || [];
  const tBox = document.getElementById('m3dTexBox');
  if (tc.length > 0 && mdl.coord_mode !== 'block') {
    tBox.style.display = 'block';
    const tSel = document.getElementById('m3dTexSel');
    tSel.innerHTML = tc.map(t => `<option value="${esc(t.url)}">${esc(t.label)}</option>`).join('');
    m3dLoadPrimaryTexture(tc[0].url);
  } else {
    tBox.style.display = 'none';
    if (mdl.texture_url) m3dLoadPrimaryTexture(mdl.texture_url);
  }

  // Animations dropdown (split weapon/model clips and [Player] clips for simultaneous combo!)
  const allAnimKeys = Object.keys(mdl.animations || {});
  const playerAnimKeys = allAnimKeys.filter(k => k.startsWith('[Player] '));
  const modelAnimKeys = allAnimKeys.filter(k => !k.startsWith('[Player] '));
  const aSel = document.getElementById('m3dAnimSel');
  const pRow = document.getElementById('m3dPlayerAnimRow');
  const pSel = document.getElementById('m3dPlayerAnimSel');
  M3D.playerAnimName = '';
  if (playerAnimKeys.length > 0 && document.getElementById('m3dShowPlayer').checked) {
    pRow.style.display = 'block';
    pSel.innerHTML = `<option value="">(Player đứng yên)</option>` + playerAnimKeys.map(k => {
      const a = mdl.animations[k];
      return `<option value="${esc(k)}">${esc(k.replace('[Player] ', ''))} (${a.length.toFixed(2)}s / ${Math.round(a.length*20)}t)</option>`;
    }).join('');
    pSel.value = playerAnimKeys[0];
    M3D.playerAnimName = playerAnimKeys[0];
  } else {
    pRow.style.display = 'none';
    pSel.innerHTML = '';
  }
  const listKeys = modelAnimKeys.length > 0 ? modelAnimKeys : allAnimKeys;
  if (listKeys.length > 0) {
    aSel.innerHTML = `<option value="">(Tư thế tĩnh / Rest Pose)</option>` + listKeys.map(k => {
      const a = mdl.animations[k];
      return `<option value="${esc(k)}">${esc(k)} (${a.length.toFixed(2)}s / ${Math.round(a.length*20)}t)</option>`;
    }).join('');
    const defA = listKeys.includes('hold_third_person')
      ? 'hold_third_person'
      : (listKeys.includes('third_person_hold')
        ? 'third_person_hold'
        : (listKeys.includes('idle')
          ? 'idle'
          : (listKeys.find(k => k.endsWith('.idle') || k.endsWith('_idle')) || listKeys.find(k => !k.includes('look_at')) || listKeys[0])));
    aSel.value = defA;
    m3dSelectAnim(defA);
  } else {
    aSel.innerHTML = `<option value="">(Xem khối 3D tĩnh)</option>`;
    M3D.animName = '';
    document.getElementById('m3dTimeLbl').textContent = kind === 'block' ? 'Block 3D' : 'Rest Pose';
  }

  // Bones / Elements checklist
  const visSet = new Set(mdl.visibility_bones || []);
  const sortedBones = [...mdl.bones].sort((a, b) => (visSet.has(b.name)?1:0) - (visSet.has(a.name)?1:0));
  document.getElementById('m3dBoneCount').textContent = mdl.bones.length;
  document.getElementById('m3dBoneList').innerHTML = sortedBones.map(b => {
    const chk = !M3D.hiddenBones.has(b.name) ? 'checked' : '';
    const hi = visSet.has(b.name) ? 'vis-highlight' : '';
    return `<label class="bone-item ${hi}"><input type="checkbox" data-bone="${esc(b.name)}" ${chk} onchange="m3dToggleBone('${esc(b.name)}', this.checked)"> ${esc(b.name)}${visSet.has(b.name)?' ★':''}</label>`;
  }).join('');

  M3D.lastTs = 0;
  if (!M3D.rafId) M3D.rafId = requestAnimationFrame(_renderFrame);
  loadLiveCaptureInfo();
}

async function loadLiveCaptureInfo() {
  const box = document.getElementById('m3dLiveBox');
  const img = document.getElementById('m3dLiveImg');
  const st = document.getElementById('m3dLiveStatus');
  const meta = document.getElementById('m3dLiveMeta');
  if (!box || !M3D.curId) return;
  box.style.display = 'none';
  img.style.display = 'none';
  const modId = document.getElementById('modSelect').value;
  const isBaby = !!(M3D.model && String(M3D.model.active_variant || '').toLowerCase().includes('baby'));
  try {
    const res = await fetch(`/api/capture_info?mod=${encodeURIComponent(modId)}&kind=${encodeURIComponent(M3D.curKind || 'entity')}&id=${encodeURIComponent(M3D.curId)}&baby=${isBaby ? '1' : '0'}`);
    const data = await res.json();
    if (data.exists && data.url) {
      box.style.display = 'block';
      meta.textContent = `Ảnh chụp gần nhất: ${data.updated_at} (${Math.round((data.size_bytes || 0) / 1024)} KB)`;
      st.textContent = '';
      img.src = data.url;
      img.style.display = 'block';
    }
  } catch {}
}

async function captureLiveInGame() {
  if (!M3D.curId) return;
  const btn = document.getElementById('m3dLiveBtn');
  const box = document.getElementById('m3dLiveBox');
  const img = document.getElementById('m3dLiveImg');
  const st = document.getElementById('m3dLiveStatus');
  const meta = document.getElementById('m3dLiveMeta');
  const modId = document.getElementById('modSelect').value;
  const isBaby = !!(M3D.model && String(M3D.model.active_variant || '').toLowerCase().includes('baby'));
  btn.disabled = true;
  btn.textContent = '⏳ Đang chụp trong game...';
  box.style.display = 'block';
  meta.textContent = 'Đang khởi chạy Horizon offscreen cách ly...';
  st.textContent = '⏳ Đang tạo thế giới tạm (không đụng saves/), spawn mục này và chụp ảnh PNG thật (10–35 giây)...';
  try {
    const res = await fetch('/api/live_capture', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ mod_id: modId, kind: M3D.curKind || 'entity', target_id: M3D.curId, baby: isBaby }),
    });
    const data = await res.json();
    if (!data.ok) {
      meta.textContent = `Thất bại (${data.elapsed_sec || 0}s)`;
      const tailHtml = data.log_tail
        ? `<pre class="code-out" style="max-height:150px;margin-top:6px;font-size:11px">${esc(data.log_tail)}</pre>`
        : '';
      st.innerHTML = `<span style="color:var(--fail)">❌ ${esc(data.error || 'Lỗi chụp ảnh in-game')}</span>${tailHtml}`;
      return;
    }
    meta.textContent = `✅ Chụp xong trong ${data.elapsed_sec}s · ${data.full_id}${data.notes ? ' (' + data.notes + ')' : ''}`;
    st.innerHTML = data.stale_warning
      ? `<span style="color:var(--warn)">${esc(data.stale_warning)}</span>`
      : '';
    img.src = data.url;
    img.style.display = 'block';
    toast(`🎮 Đã chụp ảnh thật trong game cho ${data.full_id}!`);
  } catch (err) {
    st.innerHTML = `<span style="color:var(--fail)">❌ Lỗi kết nối: ${esc(err)}</span>`;
  } finally {
    btn.disabled = false;
    btn.textContent = '🎮 Chụp trong game thật';
  }
}

function m3dToggleDefaultEquip(show) {
  if (!M3D.model) return;
  for (const bn of (M3D.model.default_hidden_bones || [])) {
    if (show) M3D.hiddenBones.delete(bn);
    else M3D.hiddenBones.add(bn);
  }
  document.querySelectorAll('#m3dBoneList input[data-bone]').forEach(el => {
    el.checked = !M3D.hiddenBones.has(el.getAttribute('data-bone'));
  });
}

function m3dSwitchVariant(vkey) { openModel3d(M3D.curId, M3D.curKind, vkey); }
function m3dSelectAnim(name) {
  M3D.animName = name; M3D.animTime = 0; M3D.playing = true;
  document.getElementById('m3dPlayBtn').textContent = '⏸ Dừng';
  const pSel = document.getElementById('m3dPlayerAnimSel');
  if (pSel && pSel.options.length > 1 && name) {
    const nLow = name.toLowerCase();
    const pKeys = Array.from(pSel.options).map(o => o.value).filter(Boolean);
    const match = ['spin', 'charge', 'release', 'blow', 'use', 'attack_1', 'attack_2', 'attack', 'slide']
      .find(tag => nLow.includes(tag) && pKeys.some(pk => pk.toLowerCase().includes(tag)));
    if (match) {
      const pk = pKeys.find(k => k.toLowerCase().includes(match));
      pSel.value = pk;
      M3D.playerAnimName = pk;
    }
  }
}
function m3dSelectPlayerAnim(name) {
  M3D.playerAnimName = name; M3D.animTime = 0; M3D.playing = true;
  document.getElementById('m3dPlayBtn').textContent = '⏸ Dừng';
  const aSel = document.getElementById('m3dAnimSel');
  if (aSel && name) {
    const nLow = name.toLowerCase();
    const mKeys = Array.from(aSel.options).map(o => o.value).filter(Boolean);
    const pairMap = [
      ['spin', ['spin_first_person', 'spin']],
      ['charge', ['third_person_charge', 'charge_third_person', 'charge']],
      ['release', ['third_person_release', 'release_first_person', 'release']],
      ['blow', ['use_third_person', 'use_first_person']],
      ['attack', ['hold_third_person', 'third_person_hold']],
      ['slide', ['hold_third_person', 'third_person_hold']],
    ];
    for (const [tag, cands] of pairMap) {
      if (nLow.includes(tag)) {
        const mk = cands.find(c => mKeys.includes(c));
        if (mk) { aSel.value = mk; M3D.animName = mk; }
        break;
      }
    }
  }
}
function m3dTogglePlay() { M3D.playing = !M3D.playing; document.getElementById('m3dPlayBtn').textContent = M3D.playing ? '⏸ Dừng' : '▶ Phát'; }
function m3dScrubTo(v) {
  const anims = (M3D.model && M3D.model.animations) || {};
  const anim = M3D.animName ? anims[M3D.animName] : null;
  const pAnim = M3D.playerAnimName ? anims[M3D.playerAnimName] : null;
  const aLen = Math.max(anim ? (Number(anim.length) || 0) : 0, pAnim ? (Number(pAnim.length) || 0) : 0);
  if (!aLen) return;
  M3D.playing = false; document.getElementById('m3dPlayBtn').textContent = '▶ Phát';
  M3D.animTime = (Number(v) / 100) * aLen;
  document.getElementById('m3dTimeLbl').textContent = `${M3D.animTime.toFixed(2)}s (${Math.round(M3D.animTime*20)}t)`;
}
function m3dToggleBone(name, vis) { if (vis) M3D.hiddenBones.delete(name); else M3D.hiddenBones.add(name); }
function m3dResetCam() { M3D.yaw = Math.PI + 0.45; M3D.pitch = 0.28; }
function closeModel3d() {
  document.getElementById('model3dDlg').close();
  if (M3D.rafId) { cancelAnimationFrame(M3D.rafId); M3D.rafId = 0; }
}
function copyModel3dRust() { if (M3D.model && M3D.model.rust_code) copyText(M3D.model.rust_code, 'Đã copy Rust Model Code!'); }

init();
</script>
</body>
</html>
"""
