import { mount } from 'svelte';
import './styles/base.css';
import './styles/layout.css';
import App from './App.svelte';

const target = document.getElementById('app');
if (!target) {
  throw new Error('Missing #app mount point');
}

mount(App, { target });
