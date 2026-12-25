import '@fontsource-variable/inter/opsz.css'
import './app.css'
import { mount } from 'svelte'
import Island from './notch/Island.svelte'
document.documentElement.dataset.theme = 'dark'
mount(Island, { target: document.getElementById('app')! })
