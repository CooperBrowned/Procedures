import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { appUpdate } from './lib/pwa.svelte';
import { applyTheme, loadThemePreference } from './lib/theme';

applyTheme(loadThemePreference());
appUpdate.start();

const app = mount(App, { target: document.getElementById('app')! });
// The app started, so public/recover.js may act again if a later load fails.
try {
  sessionStorage.removeItem('procedures-recovered');
} catch {
  // Storage blocked: nothing to clear.
}
export default app;
