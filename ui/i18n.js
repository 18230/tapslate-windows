// UI strings. English is the fallback for every key; add a locale by filling its table.
// Locale codes match src-tauri/src/i18n.rs (the app's 17 locales).
const I18N = {
  "en": {
    hint_select: "Drag to select an area · Esc to cancel",
    hint_size: "{w} × {h} · release to translate",
    translating: "Translating… · Esc to cancel",
    hold: "{s} s · hold to see the original",
    toggle_orig: "Original",
    copy: "Copy", copied: "Copied", close: "Close",
    err_no_text: "No text found in this area",
    err_llm_config: "Set up the translation service in Settings first",
    err_network: "Network problem, please try again",
    err_auth: "The API key was rejected (401/403)",
    err_rate: "Too many requests, try again shortly",
    err_server: "The translation service had an error",
    err_generic: "Translation failed: {e}",
    open_settings: "Open Settings",
    s_title: "Settings",
    s_target: "Translate into", s_service: "Translation service (OpenAI-compatible)",
    s_base: "API base URL", s_model: "Model", s_key: "API key", s_key_hint: "Stored only on this computer",
    s_shortcut: "Shortcut", s_shortcut_hint: "Click, then press the new key combination",
    s_ui_lang: "App language", s_auto: "Follow system",
    s_save: "Save", s_saved: "Saved", s_test: "Test", s_testing: "Testing…", s_test_ok: "Connection succeeded",
    s_howto: "Press {k} anywhere, drag over the text you want translated.",
    s_autostart: "Launch at login",
    s_capfail: "Tapslate couldn't read the screen. This happens while a protected window (an admin/UAC prompt, the lock screen or DRM video) is on top. Close it and press the shortcut again.",
    s_sc_conflict: "Shortcut \"{k}\" could not be registered (it may be used by another app). Choose another shortcut and save.",
  },
  "zh-Hans": {
    hint_select: "拖动框选要翻译的区域 · Esc 取消",
    hint_size: "{w} × {h} · 松开即翻译",
    translating: "正在翻译… · Esc 取消",
    hold: "{s} 秒 · 按住查看原文",
    toggle_orig: "原文",
    copy: "复制", copied: "已复制", close: "关闭",
    err_no_text: "这个区域里没有找到文字",
    err_llm_config: "请先在设置中配置翻译服务",
    err_network: "网络异常，请重试",
    err_auth: "API 密钥被拒绝（401/403）",
    err_rate: "请求太频繁，请稍后再试",
    err_server: "翻译服务出错",
    err_generic: "翻译失败：{e}",
    open_settings: "打开设置",
    s_title: "设置",
    s_target: "翻译成", s_service: "翻译服务（兼容 OpenAI 接口）",
    s_base: "API 地址", s_model: "模型", s_key: "API 密钥", s_key_hint: "只保存在这台电脑上",
    s_shortcut: "快捷键", s_shortcut_hint: "点击后按下新的组合键",
    s_ui_lang: "界面语言", s_auto: "跟随系统",
    s_save: "保存", s_saved: "已保存", s_test: "测试连接", s_testing: "正在测试…", s_test_ok: "连接成功",
    s_howto: "在任意界面按 {k}，拖动框选要翻译的文字。",
    s_autostart: "开机自动启动",
    s_capfail: "Tapslate 没能读取屏幕。当受保护的窗口（管理员/UAC 提示、锁屏、受版权保护的视频）位于最前时会出现这种情况。请关闭后再按快捷键重试。",
    s_sc_conflict: "快捷键“{k}”注册失败（可能被其他程序占用），请更换快捷键后保存。",
  },
  "zh-Hant": {
    hint_select: "拖曳框選要翻譯的區域 · Esc 取消",
    hint_size: "{w} × {h} · 放開即翻譯",
    translating: "正在翻譯… · Esc 取消",
    hold: "{s} 秒 · 按住查看原文",
    toggle_orig: "原文",
    copy: "複製", copied: "已複製", close: "關閉",
    err_no_text: "此區域內找不到文字",
    err_llm_config: "請先在設定中配置翻譯服務",
    err_network: "網路異常，請重試",
    err_auth: "API 金鑰被拒絕（401/403）",
    err_rate: "請求過於頻繁，請稍後再試",
    err_server: "翻譯服務發生錯誤",
    err_generic: "翻譯失敗：{e}",
    open_settings: "開啟設定",
    s_title: "設定",
    s_target: "翻譯成", s_service: "翻譯服務（相容 OpenAI 介面）",
    s_base: "API 位址", s_model: "模型", s_key: "API 金鑰", s_key_hint: "僅儲存在這台電腦上",
    s_shortcut: "快捷鍵", s_shortcut_hint: "點擊後按下新的組合鍵",
    s_ui_lang: "介面語言", s_auto: "跟隨系統",
    s_save: "儲存", s_saved: "已儲存", s_test: "測試連線", s_testing: "測試中…", s_test_ok: "連線成功",
    s_howto: "在任意畫面按下 {k}，拖曳框選要翻譯的文字。",
    s_autostart: "開機自動啟動",
    s_capfail: "Tapslate 無法讀取螢幕。當受保護的視窗（系統管理員/UAC 提示、鎖定畫面、受版權保護的影片）位於最上層時會發生此情況。請關閉後再按快捷鍵重試。",
    s_sc_conflict: "快捷鍵「{k}」註冊失敗（可能已被其他程式佔用），請更換快捷鍵後儲存。",
  },
  "ja": {}, "ko": {}, "es": {}, "fr": {}, "de": {}, "pt": {}, "ru": {}, "ar": {}, "hi": {}, "id": {}, "vi": {}, "th": {}, "tr": {}, "it": {},
};
const RTL_LOCALES = ["ar"];
let LOCALE = "en";
function setLocale(l) { LOCALE = I18N[l] ? l : "en"; document.documentElement.lang = LOCALE; document.documentElement.dir = RTL_LOCALES.includes(LOCALE) ? "rtl" : "ltr"; }
function t(key, vars) {
  let s = (I18N[LOCALE] && I18N[LOCALE][key]) || I18N.en[key] || key;
  if (vars) for (const k in vars) s = s.replace("{" + k + "}", vars[k]);
  return s;
}
function applyI18n(root) { (root || document).querySelectorAll("[data-i18n]").forEach(el => el.textContent = t(el.dataset.i18n)); }
const invoke = (...a) => window.__TAURI__.core.invoke(...a);
// Custom protocol for frozen screenshots and results (macOS/Linux vs Windows URL form).
const ASSET = navigator.userAgent.includes("Windows") ? "http://tapslate.localhost/" : "tapslate://localhost/";
