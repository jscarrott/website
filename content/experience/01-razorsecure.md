---
title: Senior Rust Software Engineer & Platform Lead
org: RazorSecure
location: Remote
date: December 2019 – Present
emoji: "🚀"
accent: yellow
---
- **Railway security** I lead the architecture and development of our on-train software and the services behind it. I designed ways to update the software on trains that have no internet connection.
- **Moving a live system to Rust** I led the migration of our intrusion detection agent from Python to Rust. We replaced one component each sprint while the rest of the system kept running. The Rust agent now runs on more than 1,000 trains.
- **Keeping the agent running** I built a supervisor in Tokio so a failing monitor can restart independently. I also replaced C dependencies with Rust implementations.
- **Inspecting network traffic** I built a zero-copy packet inspection library in Rust. With eBPF and XDP acceleration, it sustained over a million packets per second with sub-microsecond latency. I also built a firewall for an embedded rail security gateway.
- **Deploying at the customer’s site** I brought around 18 services into a single Helm chart. We can deploy the platform on Azure or in a customer’s own Kubernetes cluster, even without internet access.
- **Processing large batches of alerts** Our PostgreSQL jobs were running out of memory. I led changes to indexing, partition pruning and bulk inserts that stopped those failures.
- **Testing a train without a train** I built tools that simulate journeys along real rail routes, generating GPS readings and network traffic. Our automated tests also exercise a real MQTT broker in CI.
- **Following a requirement through to sign-off** I built the Rust and React application we use for all manual testing. Teams can trace a requirement to a test plan, record evidence, sign off results and export a PDF report.

## CV
- **Platform leadership** Lead architecture across the on-train agent, web application and backend services. Designed offline deployment and configuration management for isolated networks.
- **Rust migration** Led the incremental rewrite of the intrusion detection agent from Python to Rust, now running on over 1,000 trains. Built a Tokio supervisor that restarts individual monitors after a failure.
- **Network performance** Built a zero-copy Rust packet inspection library using eBPF and XDP. Sustained over one million packets per second with sub-microsecond latency. Developed an L2–L7 firewall for an embedded rail gateway.
- **Deployment** Consolidated around 18 services into one Helm chart for Azure, on-premises and air-gapped Kubernetes deployments. Automated releases with GitHub Actions.
- **Data processing** Eliminated out-of-memory failures in PostgreSQL alert batches through functional indexes, partition pruning and bulk inserts.
- **Test infrastructure** Built the Rust and React platform used for all manual testing, from requirements tracking to evidence capture and sign-off. Developed rail traffic generators and automated tests using a real MQTT broker.
