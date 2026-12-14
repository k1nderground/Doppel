import {createRoot} from 'react-dom/client';
import {App} from './app/App';
import {AuxWindow} from './app/AuxWindow';
import './styles.css';
const kind=new URLSearchParams(location.search).get('window');
createRoot(document.getElementById('root')!).render(kind==='history'||kind==='settings'?<AuxWindow kind={kind}/>:<App/>);
