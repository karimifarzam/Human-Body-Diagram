/** The site this app is a page of, where the build names one */
const { VITE_HOME: url, VITE_HOME_NAME: name } = import.meta.env
export const HOME = url && name ? { url, name } : null
