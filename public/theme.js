// Before the first paint, so a dark window does not flash white. lib/theme.ts does the rest.
;(function () {
  var theme = localStorage.getItem("theme")
  var dark = theme === "dark" || (theme !== "light" && matchMedia("(prefers-color-scheme: dark)").matches)
  document.documentElement.classList.toggle("dark", dark)
})()
