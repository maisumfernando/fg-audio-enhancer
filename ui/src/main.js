import '@fontsource-variable/red-hat-display/wght.css';
import '@fontsource-variable/red-hat-text/wght.css';
import './base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { comeca } from './estado.svelte.js';

await comeca();
mount(App, { target: document.getElementById('app') });
