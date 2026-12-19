// The admin panel's own script (admin pages only; the website has none).
//
// Keeps the desktop sidebar still between pages.
//
// - htmx swaps the whole <body> on every boosted click. The sidebar has
//   hx-preserve, so htmx keeps the same element instead of redrawing it, and
//   this script copies in the new page's menu so the highlight moves to the
//   page just opened. Back and Forward get the menu that page had.
// - The menu's scroll position is tracked as the user scrolls and put back
//   after every swap, again once htmx settles and again on the next frame, so
//   nothing a browser does during a swap (moving the kept element, moving
//   focus) can leave it scrolled somewhere else.
// - Full page loads (the theme switch, signing in) keep the position through
//   sessionStorage; only then, if the current page's link is out of sight, the
//   menu scrolls just enough to show it. Clicks never move the menu.
// - The top-right account menu closes on a click outside it or Escape.
// - Menu groups (People, Content, ...): the server opens the current page's
//   group; groups the admin opened themselves stay open across pages and full
//   loads, and groups they closed stay closed unless they hold the current page.
(function () {
  "use strict";
  var KEY = "admin.sidebar-scroll";
  var OPEN_KEY = "admin.nav-open";

  var position = null; // the menu's scroll position the user left it at
  var swapping = false; // between a swap starting and settling
  var incomingNav = null; // the new page's menu, read from the response
  var navByUrl = {}; // the menu as each page drew it, for Back and Forward

  function menu() {
    return document.querySelector("[data-sidebar-scroll]");
  }

  function here() {
    return location.pathname + location.search;
  }

  // Position ------------------------------------------------------------

  function store() {
    try {
      sessionStorage.setItem(KEY, String(position));
    } catch (ignored) {
      // Storage can be off (private mode); full loads then start at the top.
    }
  }

  function stored() {
    try {
      var value = sessionStorage.getItem(KEY);
      return value === null ? null : Number(value) || 0;
    } catch (ignored) {
      return null;
    }
  }

  function track(event) {
    var element = menu();
    if (!swapping && element && event.target === element) {
      position = element.scrollTop;
    }
  }

  function putBack() {
    var element = menu();
    if (element && position !== null && element.scrollTop !== position) {
      element.scrollTop = position;
    }
  }

  function showCurrent() {
    var element = menu();
    var current = element && element.querySelector('[aria-current="page"]');
    if (!current) {
      return;
    }
    var top = current.offsetTop - element.offsetTop;
    var bottom = top + current.offsetHeight;
    if (top < element.scrollTop) {
      element.scrollTop = top;
    } else if (bottom > element.scrollTop + element.clientHeight) {
      element.scrollTop = bottom - element.clientHeight;
    }
    position = element.scrollTop;
  }

  // Groups --------------------------------------------------------------

  function openGroups() {
    try {
      var list = JSON.parse(sessionStorage.getItem(OPEN_KEY) || "[]");
      return Array.isArray(list) ? list : [];
    } catch (ignored) {
      return [];
    }
  }

  function storeOpenGroups(list) {
    try {
      sessionStorage.setItem(OPEN_KEY, JSON.stringify(list));
    } catch (ignored) {
      // As above: without storage, groups follow the current page only.
    }
  }

  // Opens the groups the admin opened, in the sidebar and the phone menu.
  function applyOpenGroups(root) {
    var open = openGroups();
    var groups = (root || document).querySelectorAll("details[data-nav-section]");
    for (var i = 0; i < groups.length; i++) {
      if (open.indexOf(groups[i].getAttribute("data-nav-section")) !== -1) {
        groups[i].open = true;
      }
    }
  }

  // Remembers a group the admin opened or closed (mouse or keyboard: both
  // click the summary). Groups the server opened are not recorded.
  function recordToggle(event) {
    var summary = event.target.closest && event.target.closest("summary");
    var group = summary && summary.parentElement;
    if (!group || !group.matches("details[data-nav-section]")) {
      return;
    }
    window.setTimeout(function () {
      var key = group.getAttribute("data-nav-section");
      var open = openGroups().filter(function (name) {
        return name !== key;
      });
      if (group.open) {
        open.push(key);
      }
      storeOpenGroups(open);
      var element = menu();
      if (element && element.contains(group)) {
        position = element.scrollTop;
      }
    }, 0);
  }

  // Highlight -----------------------------------------------------------

  function readIncomingNav(event) {
    incomingNav = null;
    var html = event.detail && event.detail.serverResponse;
    if (typeof html !== "string" || html.indexOf("admin-sidebar") === -1) {
      return;
    }
    var page = new DOMParser().parseFromString(html, "text/html");
    incomingNav = page.querySelector("#admin-sidebar [data-sidebar-scroll] nav");
  }

  function rememberNav() {
    var element = menu();
    var nav = element && element.querySelector("nav");
    if (nav) {
      navByUrl[here()] = nav.cloneNode(true);
    }
  }

  // Swaps in a menu. The link that had focus keeps it, without scrolling.
  function showNav(nav) {
    var element = menu();
    var current = element && element.querySelector("nav");
    if (!current || !nav) {
      return;
    }
    var focused = document.activeElement;
    var focusedHref = current.contains(focused) ? focused.getAttribute("href") : null;
    var fresh = document.importNode(nav, true);
    current.replaceWith(fresh);
    applyOpenGroups(fresh);
    if (focusedHref) {
      var again = fresh.querySelector('a[href="' + focusedHref + '"]');
      if (again) {
        again.focus({ preventScroll: true });
      }
    }
    putBack();
  }

  // Back or Forward: that page's menu if this tab drew it, else move the
  // highlight to the link that best matches the address.
  function showRestoredNav() {
    var saved = navByUrl[here()];
    if (saved) {
      showNav(saved);
      return;
    }
    var element = menu();
    if (!element) {
      return;
    }
    var links = element.querySelectorAll("nav a[href]");
    var best = null;
    for (var i = 0; i < links.length; i++) {
      var href = links[i].getAttribute("href");
      var matches = location.pathname === href || location.pathname.indexOf(href + "/") === 0;
      if (matches && (!best || href.length > best.getAttribute("href").length)) {
        best = links[i];
      }
    }
    var old = element.querySelector('nav [aria-current="page"]');
    if (!best || best === old) {
      return;
    }
    if (old) {
      var oldClass = old.className;
      old.className = best.className;
      best.className = oldClass;
      old.removeAttribute("aria-current");
    }
    best.setAttribute("aria-current", "page");
  }

  // Account menu ----------------------------------------------------------

  // The top-right menu closes on a click outside it, or on Escape (focus
  // goes back to its button).
  function closeAccountMenu(event) {
    var open = document.querySelector("details[data-account-menu][open]");
    if (!open) {
      return;
    }
    if (event.type === "keydown") {
      if (event.key !== "Escape") {
        return;
      }
      open.open = false;
      open.querySelector("summary").focus();
    } else if (!open.contains(event.target)) {
      open.open = false;
    }
  }

  // Wiring --------------------------------------------------------------

  function settle() {
    putBack();
    window.requestAnimationFrame(function () {
      putBack();
      swapping = false;
      store();
    });
  }

  document.addEventListener("scroll", track, true);
  document.addEventListener("click", recordToggle);
  document.addEventListener("click", closeAccountMenu);
  document.addEventListener("keydown", closeAccountMenu);

  document.addEventListener("htmx:beforeSwap", function (event) {
    if (!event.detail || !event.detail.shouldSwap) {
      return; // nothing will be swapped, so nothing will settle
    }
    var element = menu();
    if (element) {
      position = element.scrollTop;
    }
    swapping = true;
    store();
    readIncomingNav(event);
  });

  document.addEventListener("htmx:afterSwap", function () {
    // Back and Forward swap too; their menu is set on historyRestore.
    if (incomingNav) {
      showNav(incomingNav);
      incomingNav = null;
      rememberNav();
    }
    applyOpenGroups(document);
    putBack();
  });

  document.addEventListener("htmx:afterSettle", settle);

  document.addEventListener("htmx:historyRestore", function () {
    swapping = true;
    showRestoredNav();
    settle();
  });

  window.addEventListener("pagehide", function () {
    var element = menu();
    if (element) {
      position = element.scrollTop;
      store();
    }
  });

  // First load (the script is deferred, so the page is parsed by now).
  position = stored();
  applyOpenGroups(document);
  putBack();
  showCurrent();
  rememberNav();
})();
