// The side menu on small screens, and the "On this page" highlight.
"use strict";

(function () {
  const toggle = document.querySelector("[data-menu-toggle]");
  if (toggle) {
    toggle.addEventListener("click", function () {
      const open = document.body.classList.toggle("menu-open");
      toggle.setAttribute("aria-expanded", open ? "true" : "false");
    });
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && document.body.classList.contains("menu-open")) {
        document.body.classList.remove("menu-open");
        toggle.setAttribute("aria-expanded", "false");
        toggle.focus();
      }
    });
  }

  const links = Array.from(document.querySelectorAll(".toc a[href^='#']"));
  if (!links.length || !("IntersectionObserver" in window)) return;

  const byId = new Map();
  links.forEach(function (link) {
    const heading = document.getElementById(decodeURIComponent(link.hash.slice(1)));
    if (heading) byId.set(heading, link);
  });

  const visible = new Set();
  function update() {
    let current = null;
    byId.forEach(function (link, heading) {
      if (visible.has(heading) && !current) current = link;
    });
    if (!current) return;
    links.forEach(function (link) {
      link.classList.toggle("active", link === current);
    });
  }

  const observer = new IntersectionObserver(
    function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) visible.add(entry.target);
        else visible.delete(entry.target);
      });
      update();
    },
    { rootMargin: "-80px 0px -60% 0px" }
  );
  byId.forEach(function (_, heading) {
    observer.observe(heading);
  });
  if (links[0]) links[0].classList.add("active");
})();
