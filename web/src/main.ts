import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { applyTheme, loadThemePreference } from './lib/theme';

applyTheme(loadThemePreference());

export default mount(App, { target: document.getElementById('app')! });
