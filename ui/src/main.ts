import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import SettingsApp from './SettingsApp.vue'
import { settingsVmIdOf, windowLabel } from './platform'
import router, { syncSelection } from './router'
import './theme/fonts'
import './style.css'

// One bundle for every window: a VM's settings window (label `settings-<id>`) mounts the
// settings editor, the main window the app shell.
const settingsVmId = settingsVmIdOf(windowLabel())
if (settingsVmId) {
  createApp(SettingsApp, { vmId: settingsVmId }).use(createPinia()).mount('#app')
} else {
  const app = createApp(App).use(createPinia())
  syncSelection(router)
  app.use(router).mount('#app')
}
