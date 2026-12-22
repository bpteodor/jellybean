import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'
import HomeView from '../views/HomeView.vue'
import HostView from '../views/HostView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', name: 'home', component: HomeView },
  { path: '/host', name: 'host', component: HostView },
]

export default createRouter({
  // Hash history works with Tauri's custom protocol without server rewrites.
  history: createWebHashHistory(),
  routes,
})
