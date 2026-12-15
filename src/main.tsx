import React from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import './style.css';

import {setupDesktop} from './desktop';
import {initStorage} from './storage';
const root=createRoot(document.getElementById('root')!);
initStorage().then(()=>{setupDesktop();root.render(<App />);}).catch(e=>root.render(<div style={{padding:24,color:'white',background:'#111'}}>Storage could not open: {String(e)}. Restart SICKTRACK; existing data has not been cleared.</div>));
