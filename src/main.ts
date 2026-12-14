import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { installErrorForwarding } from "./lib/diagnostics";

installErrorForwarding(); // [diagnostics] erros não tratados vão para o log do backend

mount(App, { target: document.getElementById("app")! });
