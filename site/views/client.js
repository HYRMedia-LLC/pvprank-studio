const navbar = document.querySelector(".navbar")
const menu = navbar.querySelector(".menu")

function setMenu(open) {
  navbar.classList.toggle("open", open)
  menu.setAttribute("aria-expanded", String(open))
}

menu.addEventListener("click", () => {
  const open = !navbar.classList.contains("open")
  setMenu(open)
  if (open) navbar.querySelector(".nav-links a").focus()
})
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && navbar.classList.contains("open")) {
    setMenu(false)
    menu.focus()
  }
})
document.addEventListener("click", event => {
  if (!navbar.contains(event.target)) setMenu(false)
})
document.addEventListener("focusin", event => {
  if (!navbar.contains(event.target)) setMenu(false)
})

const toggle = document.querySelector(".switch")
if (toggle) {
  const results = document.querySelectorAll(".result")
  const status = document.querySelector(".example [role=status]")
  function showRanking() {
    const selected = toggle.querySelector("input:checked")
    for (const result of results) result.hidden = result.id !== selected.value
    status.textContent = document.getElementById(selected.value).querySelector(".count").textContent
  }
  toggle.addEventListener("change", showRanking)
  window.addEventListener("pageshow", showRanking)
  showRanking()
  toggle.hidden = false
}
