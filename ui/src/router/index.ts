import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'
import HomeView from '../views/HomeView.vue'
import HostView from '../views/HostView.vue'
import LibraryDebugView from '../views/LibraryDebugView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', name: 'home', component: HomeView },
  { path: '/library', name: 'library', component: LibraryDebugView },
  { path: '/host', name: 'host', component: HostView },
]

// The component gallery exists only in development builds.
if (import.meta.env.DEV) {
  routes.push({
    path: '/gallery',
    name: 'gallery',
    component: () => import('../views/GalleryView.vue'),
  })
}

export default createRouter({
  // Hash history works with Tauri's custom protocol without server rewrites.
  history: createWebHashHistory(),
  routes,
})
