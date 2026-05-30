import { BrowserRouter as Router, Routes, Route } from 'react-router-dom';
import { LobbyPage } from '@/pages/LobbyPage';
import { SessionPage } from '@/pages/SessionPage';
import './index.css';

function App() {
  return (
    <Router>
      <Routes>
        <Route path="/" element={<LobbyPage />} />
        <Route path="/session/:sessionId" element={<SessionPage />} />
      </Routes>
    </Router>
  );
}

export default App;
