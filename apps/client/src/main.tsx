import "./polyfills";
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { CloudAccountContext } from "./features/cloud/CloudAccountContext";
import { CloudAccountPage } from "./features/cloud/CloudAccountPage";
import { CloudLoginPage } from "./features/cloud/CloudLoginPage";
import { withoutAppBase } from "./platform/app-paths";
import { createCloudAccountRuntime } from "./platform/cloud-bootstrap";
import "./styles.css";

function RootRouter() {
  const [route, setRoute] = useState(() => withoutAppBase(window.location.pathname));

  useEffect(() => {
    const syncRoute = () => setRoute(withoutAppBase(window.location.pathname));
    window.addEventListener("popstate", syncRoute);
    return () => window.removeEventListener("popstate", syncRoute);
  }, []);

  if (route === "/cloud/login" || route === "/cloud/login/") {
    return <CloudLoginPage />;
  }
  if (route === "/conta" || route === "/conta/") {
    return <CloudAccountPage />;
  }
  return <App />;
}

const root = document.getElementById("root");

if (!root) {
  throw new Error("NEXOHUB_ROOT_NOT_FOUND");
}

const account = await createCloudAccountRuntime();
createRoot(root).render(
  <StrictMode>
    <CloudAccountContext.Provider value={account}>
      <RootRouter />
    </CloudAccountContext.Provider>
  </StrictMode>,
);
