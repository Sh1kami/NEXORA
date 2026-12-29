import { mount } from 'svelte';
import App from './App.svelte';
import Updater from './Updater.svelte';
import AchievementNotice from './AchievementNotice.svelte';
import './styles.css';
import './liquid.css';
import './workspace.css';
import './rose-sunset.css';
const view = new URL(location.href).searchParams.get('view') ?? 'main';
const updater = view === 'updater';
document.documentElement.classList.add(view === 'main' ? 'main-window' : 'child-window');
if(view==='main'){document.documentElement.dataset.windowMaximized='0';document.documentElement.dataset.mainStage='startup';}
document.documentElement.dataset.liquid = 'on';
document.documentElement.dataset.effects = 'balanced';
// Wait for durable appearance preferences before allowing decorative effects.
document.documentElement.dataset.fx = 'off';
mount(view==='achievement' ? AchievementNotice : updater ? Updater : App, { target: document.getElementById('app')! });
