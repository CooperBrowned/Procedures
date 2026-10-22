import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { appUpdate } from './lib/pwa.svelte';
import { applyTheme, loadThemePreference } from './lib/theme';

applyTheme(loadThemePreference());
appUpdate.start();

export default mount(App, { target: document.getElementById('app')! });
