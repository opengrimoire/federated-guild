import { flushSync, mount } from "svelte";
import { preferences } from "$lib/app/preferences.svelte";
import { loadBackend } from "$lib/backend";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");
if (!target) throw new Error("index.html has no #app element");

const backend = await loadBackend();
await preferences.load(backend);
mount(App, { target, props: { backend } });
flushSync();
await backend.showWindow();
