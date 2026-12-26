// ==UserScript==
// @name         Iruka: YouTube links open in the app
// @namespace    iruka
// @version      1.1.0
// @description  A click on a YouTube video, Short, playlist or channel on any page opens it in Iruka instead of a new tab. Hold Shift to stay in the browser.
// @license      MIT
// @match        *://*/*
// @grant        GM_getValue
// @grant        GM_setValue
// @grant        GM_registerMenuCommand
// @run-at       document-start
// @noframes
// ==/UserScript==

// The first click on each site asks whether it may open Iruka: tick "Always allow".
(function () {
  "use strict";

  const YOUTUBE = /^(www\.|m\.)?(youtube\.com|youtu\.be)$/;
  const on = () => GM_getValue("on", true);

  /** The page of YouTube a link leads to, if Iruka can show it. */
  function page(link) {
    let u;
    try {
      u = new URL(link, location.href);
    } catch {
      return null;
    }
    if (!/^https?:$/.test(u.protocol)) return null;
    if (!YOUTUBE.test(u.hostname)) {
      // Google, Facebook, Steam and others send clicks through a page of their own
      if (!/\/(url|l\.php|linkfilter\/?|redirect|away|out)$/.test(u.pathname)) return null;
      for (const key of ["url", "q", "u", "to"]) {
        const inner = u.searchParams.get(key);
        if (inner && /^https?:\/\//.test(inner)) return page(inner);
      }
      return null;
    }
    const id = /^[\w-]{11}$/;
    const [first, second] = u.pathname.split("/").filter(Boolean);
    const shown =
      u.hostname.endsWith("youtu.be") ? id.test(first || "") :
      first === "watch" ? id.test(u.searchParams.get("v") || "") :
      first === "shorts" || first === "live" ? id.test(second || "") :
      first === "playlist" ? !!u.searchParams.get("list") :
      first === "channel" ? /^UC[\w-]+$/.test(second || "") :
      false;
    return shown ? u.href : null;
  }

  function open(url) {
    location.href = "iruka://open?url=" + encodeURIComponent(url);
  }

  function clicked(e) {
    if (!on() || (e.type === "auxclick" && e.button !== 1)) return;
    const a = e.composedPath().find((n) => n instanceof Element && n.localName === "a" && n.href);
    const url = a && page(String(a.href.baseVal ?? a.href));
    if (!url) return;
    if (e.shiftKey) {
      GM_setValue("stay", Date.now());
      return;
    }
    e.preventDefault();
    e.stopImmediatePropagation();
    open(url);
  }

  if (location.hostname === "127.0.0.1" && location.pathname === "/iruka-check") {
    // Iruka's own page (step 3 in its settings) shows whether scripts run in this browser
    const seen = () => document.documentElement.classList.add("runs");
    document.documentElement ? seen() : document.addEventListener("DOMContentLoaded", seen);
  }

  if (YOUTUBE.test(location.hostname)) {
    // YouTube itself is left alone, except where a link of another site led here after all
    let from = "";
    try {
      from = new URL(document.referrer).hostname;
    } catch {}
    const fresh = performance.getEntriesByType("navigation")[0]?.type === "navigate";
    const url = page(location.href);
    const elsewhere = from && !YOUTUBE.test(from) && !/^(accounts\.google|consent\.youtube|music\.youtube|studio\.youtube)\.com$/.test(from);
    const wanted = Date.now() - GM_getValue("stay", 0) < 15000;
    if (on() && url && elsewhere && fresh && !wanted) {
      // the film goes on in Iruka, not in both
      const hush = (e) => e.target.pause && e.target.pause();
      document.addEventListener("play", hush, true);
      setTimeout(() => document.removeEventListener("play", hush, true), 8000);
      open(url);
    }
  } else {
    window.addEventListener("click", clicked, true);
    window.addEventListener("auxclick", clicked, true);
  }

  GM_registerMenuCommand(on() ? "Leave YouTube links in the browser" : "Open YouTube links in Iruka", () => {
    GM_setValue("on", !on());
    location.reload();
  });
})();
