import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import router, { syncSelection } from './router'
import './style.css'

const app = createApp(App).use(createPinia())
syncSelection(router)
app.use(router).mount('#app')
