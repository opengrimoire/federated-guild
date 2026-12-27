import { mount } from "svelte";
import Parts from "./Parts.svelte";
import "../app.css";

const target = document.getElementById("app");
if (!target) throw new Error("parts.html has no #app element");

// The address chooses the theme, for example `parts.html?dark`.
document.documentElement.dataset["theme"] = location.search === "?dark" ? "dark" : "light";
mount(Parts, { target });
