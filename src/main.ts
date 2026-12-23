import "./assets/style.css";
import { createApp } from "vue";

// Include only the UI matching the native commands in this build.
const player = import.meta.env.WINDOWS_PLAYER
  ? new URLSearchParams(location.search).has("guide")
    ? import("./practice/Guide.vue")
    : import("./player/Player.vue")
  : import("./App.vue");

void player.then(({ default: App }) => createApp(App).mount("#app"));
