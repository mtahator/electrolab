//! Names every library knows without a pack (design §19.3): one method under the names different
//! fields give it, and how well-known methods stand to each other. A knowledge pack adds far
//! more; these few are the ones a reader would be surprised not to see joined.
//!
//! Rules of the table: a row of [`SAME`] holds names textbooks use for one and the same method
//! (never a method and its relative); every sentence of [`RELATED`] is true as written and is
//! shown as the reason of the link.

use ep_connections_contract::Relation;

/// Where a built-in name or relation is said to come from.
pub const SEEN_IN: &str = "built in";

/// One method per row: `(name, field that uses the name)`, the usual name first.
pub const SAME: &[&[(&str, &str)]] = &[
    &[
        ("proper orthogonal decomposition", "fluid dynamics"),
        ("principal component analysis", "statistics"),
        ("Karhunen–Loève decomposition", "signal processing"),
        ("Karhunen–Loève expansion", "stochastic processes"),
        ("Karhunen–Loève transform", "signal processing"),
        ("empirical orthogonal function analysis", "meteorology"),
        ("Hotelling transform", "image processing"),
    ],
    &[
        ("Gaussian process regression", "machine learning"),
        ("kriging", "geostatistics"),
        ("Wiener–Kolmogorov prediction", "signal processing"),
    ],
    &[
        ("Tikhonov regularization", "inverse problems"),
        ("ridge regression", "statistics"),
        ("L2 regularization", "machine learning"),
    ],
    &[
        ("lasso", "statistics"),
        ("L1 regularization", "machine learning"),
        ("basis pursuit denoising", "signal processing"),
    ],
    &[
        ("automatic differentiation", "machine learning"),
        ("algorithmic differentiation", "scientific computing"),
        ("computational differentiation", "scientific computing"),
    ],
    &[
        ("backpropagation", "machine learning"),
        (
            "reverse-mode automatic differentiation",
            "scientific computing",
        ),
        ("reverse accumulation", "scientific computing"),
    ],
    &[
        ("Newton's method", "numerical analysis"),
        ("Newton–Raphson method", "engineering"),
    ],
    &[
        ("gradient descent", "optimization"),
        ("steepest descent", "numerical analysis"),
        ("method of steepest descent", "numerical analysis"),
    ],
    &[
        ("forward Euler method", "numerical analysis"),
        ("explicit Euler method", "numerical analysis"),
    ],
    &[
        ("backward Euler method", "numerical analysis"),
        ("implicit Euler method", "numerical analysis"),
    ],
    &[
        ("Verlet integration", "molecular dynamics"),
        ("Störmer–Verlet method", "numerical analysis"),
    ],
    &[
        ("finite element method", "engineering"),
        ("finite element analysis", "engineering"),
    ],
    &[
        ("Galerkin method", "numerical analysis"),
        ("Bubnov–Galerkin method", "mechanics"),
    ],
    &[
        ("Ritz method", "mechanics"),
        ("Rayleigh–Ritz method", "mechanics"),
    ],
    &[
        ("boundary element method", "engineering"),
        ("boundary integral equation method", "applied mathematics"),
    ],
    &[
        ("finite volume method", "computational fluid dynamics"),
        ("control volume method", "heat transfer"),
    ],
    &[
        ("finite-difference time-domain method", "electromagnetics"),
        ("Yee's method", "electromagnetics"),
    ],
    &[
        ("conjugate gradient method", "numerical linear algebra"),
        ("method of conjugate gradients", "numerical linear algebra"),
    ],
    &[
        ("Kalman filter", "control"),
        ("linear quadratic estimation", "control"),
    ],
    &[
        ("particle filter", "signal processing"),
        ("sequential Monte Carlo", "statistics"),
    ],
    &[
        ("least squares", "statistics"),
        ("ordinary least squares", "econometrics"),
        ("linear least squares", "numerical analysis"),
    ],
    &[
        ("total least squares", "numerical analysis"),
        ("errors-in-variables regression", "statistics"),
        ("orthogonal distance regression", "metrology"),
    ],
    &[
        ("Levenberg–Marquardt algorithm", "optimization"),
        ("damped least squares", "robotics"),
    ],
    &[
        ("Monte Carlo method", "physics"),
        ("Monte Carlo simulation", "engineering"),
    ],
    &[
        ("expectation–maximization algorithm", "statistics"),
        ("EM algorithm", "machine learning"),
    ],
    &[
        ("variational inference", "machine learning"),
        ("variational Bayes", "statistics"),
    ],
    &[
        ("Bayesian optimization", "machine learning"),
        ("sequential model-based optimization", "optimization"),
    ],
    &[
        ("model order reduction", "control"),
        ("reduced-order modelling", "fluid dynamics"),
        ("reduced order model", "engineering"),
        ("model reduction", "applied mathematics"),
    ],
    &[
        ("surrogate model", "engineering"),
        ("metamodel", "design optimization"),
        ("emulator", "statistics"),
    ],
    &[
        ("model predictive control", "control"),
        ("receding horizon control", "control"),
        ("moving horizon control", "control"),
    ],
    &[
        ("compressed sensing", "signal processing"),
        ("compressive sensing", "signal processing"),
        ("compressive sampling", "statistics"),
    ],
    &[
        ("separation of variables", "applied mathematics"),
        ("Fourier method", "physics"),
    ],
    &[
        ("Nelder–Mead method", "optimization"),
        ("downhill simplex method", "optimization"),
    ],
    &[
        ("power iteration", "numerical linear algebra"),
        ("power method", "numerical linear algebra"),
        ("von Mises iteration", "numerical linear algebra"),
    ],
    &[
        ("Hartree–Fock method", "quantum chemistry"),
        ("self-consistent field method", "quantum chemistry"),
    ],
    &[
        ("subgrid-scale model", "turbulence"),
        ("subgrid model", "turbulence"),
        ("sub-grid scale model", "turbulence"),
    ],
    &[
        ("deep operator network", "machine learning"),
        ("DeepONet", "machine learning"),
    ],
    &[
        ("split-step Fourier method", "optics"),
        ("split-step method", "optics"),
    ],
];

/// How two methods stand: `(method, relation to, other method, the sentence shown)`.
pub const RELATED: &[(&str, Relation, &str, &str)] = &[
    (
        "finite element method",
        Relation::SpecialCaseOf,
        "Galerkin method",
        "The finite element method is a Galerkin method whose trial and test functions are piecewise polynomials on a mesh.",
    ),
    (
        "Galerkin method",
        Relation::SpecialCaseOf,
        "method of weighted residuals",
        "The Galerkin method is the method of weighted residuals with the trial functions themselves as weights.",
    ),
    (
        "collocation method",
        Relation::SpecialCaseOf,
        "method of weighted residuals",
        "The collocation method is the method of weighted residuals with Dirac delta functions as weights.",
    ),
    (
        "Ritz method",
        Relation::SameFamily,
        "Galerkin method",
        "For a symmetric positive-definite problem the Ritz method and the Galerkin method give the same equations.",
    ),
    (
        "backpropagation",
        Relation::SpecialCaseOf,
        "automatic differentiation",
        "Backpropagation is reverse-mode automatic differentiation applied to the loss of a neural network.",
    ),
    (
        "adjoint method",
        Relation::SameFamily,
        "backpropagation",
        "The discrete adjoint method and backpropagation both carry sensitivities backwards through a computation to get the gradient at the cost of one more solve.",
    ),
    (
        "stochastic gradient descent",
        Relation::VariantOf,
        "gradient descent",
        "Stochastic gradient descent is gradient descent with the gradient estimated on a random part of the data.",
    ),
    (
        "weight decay",
        Relation::VariantOf,
        "Tikhonov regularization",
        "With plain gradient descent, weight decay is the same as an L2 (Tikhonov) penalty on the weights.",
    ),
    (
        "singular value decomposition",
        Relation::SameFamily,
        "proper orthogonal decomposition",
        "The modes of a proper orthogonal decomposition are the singular vectors of the snapshot matrix.",
    ),
    (
        "autoencoder",
        Relation::GeneralisationOf,
        "proper orthogonal decomposition",
        "A linear autoencoder learns the subspace of principal component analysis; a nonlinear one generalises it.",
    ),
    (
        "dynamic mode decomposition",
        Relation::SameFamily,
        "Koopman operator",
        "Dynamic mode decomposition approximates the eigenvalues and modes of the Koopman operator from data.",
    ),
    (
        "kernel ridge regression",
        Relation::SameFamily,
        "Gaussian process regression",
        "The prediction of kernel ridge regression is the posterior mean of Gaussian process regression with the same kernel.",
    ),
    (
        "Markov chain Monte Carlo",
        Relation::SpecialCaseOf,
        "Monte Carlo method",
        "Markov chain Monte Carlo is a Monte Carlo method that draws its samples from a Markov chain.",
    ),
    (
        "Metropolis–Hastings algorithm",
        Relation::SpecialCaseOf,
        "Markov chain Monte Carlo",
        "The Metropolis–Hastings algorithm is a Markov chain Monte Carlo method.",
    ),
    (
        "quasi-Monte Carlo method",
        Relation::VariantOf,
        "Monte Carlo method",
        "The quasi-Monte Carlo method is the Monte Carlo method with low-discrepancy points in place of random ones.",
    ),
    (
        "ensemble Kalman filter",
        Relation::VariantOf,
        "Kalman filter",
        "The ensemble Kalman filter is a Kalman filter whose covariances are estimated from an ensemble of states.",
    ),
    (
        "extended Kalman filter",
        Relation::VariantOf,
        "Kalman filter",
        "The extended Kalman filter is the Kalman filter applied to a model linearised about the current estimate.",
    ),
    (
        "forward Euler method",
        Relation::SpecialCaseOf,
        "Runge–Kutta method",
        "The forward Euler method is the Runge–Kutta method with one stage.",
    ),
    (
        "leapfrog integration",
        Relation::VariantOf,
        "Verlet integration",
        "Leapfrog integration and velocity Verlet integration give the same positions; they differ in when the velocity is known.",
    ),
    (
        "Lanczos algorithm",
        Relation::SpecialCaseOf,
        "Arnoldi iteration",
        "The Lanczos algorithm is the Arnoldi iteration for a Hermitian matrix.",
    ),
    (
        "split-step Fourier method",
        Relation::SpecialCaseOf,
        "operator splitting",
        "The split-step Fourier method is operator splitting with the linear part solved in Fourier space.",
    ),
    (
        "Strang splitting",
        Relation::SpecialCaseOf,
        "operator splitting",
        "Strang splitting is a second-order operator splitting.",
    ),
    (
        "Smagorinsky model",
        Relation::SpecialCaseOf,
        "eddy viscosity model",
        "The Smagorinsky model is an eddy viscosity model with the viscosity set by the resolved strain rate and the grid size.",
    ),
    (
        "Fourier neural operator",
        Relation::SpecialCaseOf,
        "neural operator",
        "The Fourier neural operator is a neural operator whose integral kernels act in Fourier space.",
    ),
    (
        "deep operator network",
        Relation::SameFamily,
        "neural operator",
        "Deep operator networks and neural operators both learn a map between function spaces.",
    ),
    (
        "variational physics-informed neural network",
        Relation::VariantOf,
        "physics-informed neural network",
        "A variational physics-informed neural network trains on the weak form of the equation in place of its pointwise residual.",
    ),
    (
        "deep Galerkin method",
        Relation::SameFamily,
        "physics-informed neural network",
        "The deep Galerkin method and physics-informed neural networks both train a network on the residual of the equation at sampled points.",
    ),
    (
        "Karush–Kuhn–Tucker conditions",
        Relation::GeneralisationOf,
        "Lagrange multiplier method",
        "The Karush–Kuhn–Tucker conditions generalise the method of Lagrange multipliers to inequality constraints.",
    ),
    (
        "Fick's law",
        Relation::SameFamily,
        "Fourier's law",
        "Fick's law of diffusion and Fourier's law of heat conduction have one form: a flux proportional to the gradient of a potential.",
    ),
    (
        "Darcy's law",
        Relation::SameFamily,
        "Fourier's law",
        "Darcy's law of flow in porous media and Fourier's law of heat conduction have one form: a flux proportional to the gradient of a potential.",
    ),
    (
        "Ohm's law",
        Relation::SameFamily,
        "Fourier's law",
        "Ohm's law of electric conduction and Fourier's law of heat conduction have one form: a flux proportional to the gradient of a potential.",
    ),
];

/// Methods known by one name, so a text that names one is seen to (design §19.3): numerical
/// methods, models and techniques a reader of any field meets.
pub const KNOWN: &[&str] = &[
    "large eddy simulation",
    "direct numerical simulation",
    "Reynolds-averaged Navier–Stokes",
    "detached eddy simulation",
    "Reynolds stress model",
    "k-epsilon model",
    "k-omega model",
    "Spalart–Allmaras model",
    "eddy viscosity model",
    "lattice Boltzmann method",
    "smoothed particle hydrodynamics",
    "immersed boundary method",
    "level set method",
    "volume of fluid method",
    "phase field method",
    "discontinuous Galerkin method",
    "spectral element method",
    "spectral method",
    "finite difference method",
    "multigrid method",
    "domain decomposition method",
    "method of lines",
    "Runge–Kutta method",
    "Crank–Nicolson method",
    "molecular dynamics",
    "density functional theory",
    "importance sampling",
    "simulated annealing",
    "genetic algorithm",
    "particle swarm optimization",
    "dynamic programming",
    "reinforcement learning",
    "deep reinforcement learning",
    "convolutional neural network",
    "recurrent neural network",
    "long short-term memory",
    "graph neural network",
    "generative adversarial network",
    "variational autoencoder",
    "transfer learning",
    "random forest",
    "support vector machine",
    "k-means clustering",
    "Gaussian mixture model",
    "hidden Markov model",
    "polynomial chaos expansion",
    "uncertainty quantification",
    "sensitivity analysis",
    "data assimilation",
    "system identification",
    "sparse identification of nonlinear dynamics",
    "wavelet transform",
    "Fourier transform",
    "fast Fourier transform",
    "Laplace transform",
    "perturbation theory",
    "linear stability analysis",
    "bifurcation analysis",
    "optimal control",
    "linear quadratic regulator",
    "topology optimization",
    "isogeometric analysis",
    "radial basis function",
    "moving least squares",
    "operator learning",
    "physics-informed neural network",
];

/// Abbreviations titles use in place of a name, written in capitals as given here.
pub const SHORT: &[(&str, &str)] = &[
    ("LES", "large eddy simulation"),
    ("DNS", "direct numerical simulation"),
    ("RANS", "Reynolds-averaged Navier–Stokes"),
    ("DES", "detached eddy simulation"),
    ("LBM", "lattice Boltzmann method"),
    ("SPH", "smoothed particle hydrodynamics"),
    ("FEM", "finite element method"),
    ("FVM", "finite volume method"),
    ("FDM", "finite difference method"),
    ("BEM", "boundary element method"),
    ("FDTD", "finite-difference time-domain method"),
    ("POD", "proper orthogonal decomposition"),
    ("PCA", "principal component analysis"),
    ("DMD", "dynamic mode decomposition"),
    ("SVD", "singular value decomposition"),
    ("PINN", "physics-informed neural network"),
    ("PINNs", "physics-informed neural network"),
    ("MPC", "model predictive control"),
    ("MCMC", "Markov chain Monte Carlo"),
    ("SGD", "stochastic gradient descent"),
    ("CNN", "convolutional neural network"),
    ("RNN", "recurrent neural network"),
    ("LSTM", "long short-term memory"),
    ("GNN", "graph neural network"),
    ("GAN", "generative adversarial network"),
    ("DFT", "density functional theory"),
    ("FFT", "fast Fourier transform"),
    ("ROM", "model order reduction"),
];
